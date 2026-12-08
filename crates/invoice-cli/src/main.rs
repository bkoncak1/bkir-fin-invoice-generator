//! `invoice`: render invoices to PDF and UBL e-invoice XML.

use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};
use clap::{Parser, Subcommand};
use invoice_core::store::{IssuedFile, safe_file_name};
use invoice_core::ubl::{self, Attachment, UblOptions};
use invoice_core::{FileStore, ResolvedInvoice, Store, resolve};
use invoice_render::{Locale, Renderer};

#[derive(Parser)]
#[command(
    name = "invoice",
    version,
    about = "Render invoices to PDF and UBL e-invoice XML"
)]
struct Cli {
    /// Data directory with seller.toml, services.toml, customers/, quotes/ and invoices/
    #[arg(
        long,
        short = 'd',
        global = true,
        env = "INVOICE_DATA",
        default_value = "."
    )]
    data: PathBuf,

    /// Theme override (TOML with only the values that differ); defaults to <data>/theme.toml if present
    #[arg(long, global = true)]
    theme: Option<PathBuf>,

    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Print the resolved invoice as JSON: every value final, as the template receives it
    Resolve {
        /// Invoice file, or its name in <data>/invoices/
        invoice: PathBuf,
    },
    /// Render a draft PDF (and optionally PNG previews or the e-invoice XML)
    Render {
        invoice: PathBuf,
        /// Output PDF; defaults to out/<number>.pdf
        #[arg(long, short = 'o')]
        output: Option<PathBuf>,
        /// Also write the e-invoice XML next to the PDF
        #[arg(long)]
        xml: bool,
        /// Write PNG previews instead of a PDF
        #[arg(long)]
        png: bool,
        /// Resolution of PNG previews
        #[arg(long, default_value_t = 144.0)]
        ppi: f32,
    },
    /// Check invoices: resolve, validate and build the e-invoice XML, without writing anything
    Check {
        #[arg(required = true)]
        invoices: Vec<PathBuf>,
    },
    /// Issue an invoice: write PDF, e-invoice XML and JSON snapshot to <data>/issued/<number>/.
    /// An issued number is never overwritten.
    Issue {
        invoice: PathBuf,
        /// Skip the e-invoice XML
        #[arg(long)]
        no_xml: bool,
    },
}

fn main() -> Result<()> {
    let cli = Cli::parse();
    let store = FileStore::new(&cli.data);
    if !cli.data.join("seller.toml").is_file() {
        bail!(
            "no seller.toml in data directory {}; pass --data <dir> or set INVOICE_DATA",
            cli.data.display()
        );
    }

    match &cli.command {
        Command::Resolve { invoice } => {
            let inv = load(&store, invoice)?;
            println!("{}", serde_json::to_string_pretty(&inv)?);
        }
        Command::Render {
            invoice,
            output,
            xml,
            png,
            ppi,
        } => {
            let inv = load(&store, invoice)?;
            let renderer = renderer(&cli)?;
            let out = output.clone().unwrap_or_else(|| {
                Path::new("out").join(format!("{}.pdf", safe_file_name(&inv.number)))
            });
            if let Some(dir) = out.parent().filter(|d| !d.as_os_str().is_empty()) {
                fs::create_dir_all(dir).with_context(|| format!("creating {}", dir.display()))?;
            }
            if *png {
                let pages = renderer.png(&inv, *ppi)?;
                for (i, page) in pages.iter().enumerate() {
                    let path = out.with_file_name(format!(
                        "{}-{}.png",
                        out.file_stem().unwrap_or_default().to_string_lossy(),
                        i + 1
                    ));
                    write(&path, page)?;
                }
            } else {
                let pdf = renderer.pdf(&inv)?;
                write(&out, &pdf)?;
                if *xml {
                    let locale = renderer.locale()?;
                    let file_name = out
                        .file_name()
                        .unwrap_or_default()
                        .to_string_lossy()
                        .into_owned();
                    let xml = e_invoice(&inv, &locale, Some((&file_name, &pdf)))?;
                    write(&out.with_extension("xml"), xml.as_bytes())?;
                }
            }
        }
        Command::Check { invoices } => {
            let locale = renderer(&cli)?.locale()?;
            let mut failed = 0;
            for path in invoices {
                match load(&store, path).and_then(|inv| e_invoice(&inv, &locale, None).map(|_| inv))
                {
                    Ok(inv) => println!(
                        "ok    {}  {}  net {}  vat {}  total {} {}",
                        inv.number,
                        inv.customer.name,
                        inv.net,
                        inv.vat_total,
                        inv.total,
                        inv.currency
                    ),
                    Err(e) => {
                        failed += 1;
                        println!("error {}: {e:#}", path.display());
                    }
                }
            }
            if failed > 0 {
                bail!("{failed} of {} invoices failed", invoices.len());
            }
        }
        Command::Issue { invoice, no_xml } => {
            let inv = load(&store, invoice)?;
            if store.is_issued(&inv.number)? {
                bail!("invoice {} has already been issued", inv.number);
            }
            let renderer = renderer(&cli)?;
            let pdf = renderer.pdf(&inv)?;
            // Build everything before writing, so a failure leaves nothing half-issued
            let xml = if *no_xml {
                None
            } else {
                Some(e_invoice(
                    &inv,
                    &renderer.locale()?,
                    Some(("invoice.pdf", &pdf)),
                )?)
            };
            let json = serde_json::to_string_pretty(&inv)?;
            let mut files = vec![
                IssuedFile {
                    name: "invoice.pdf",
                    bytes: &pdf,
                },
                IssuedFile {
                    name: "invoice.json",
                    bytes: json.as_bytes(),
                },
            ];
            if let Some(xml) = &xml {
                files.push(IssuedFile {
                    name: "invoice.xml",
                    bytes: xml.as_bytes(),
                });
            }
            let dir = store.issue(&inv.number, &files)?;
            println!("issued {} -> {dir}", inv.number);
        }
    }
    Ok(())
}

fn load(store: &FileStore, invoice: &Path) -> Result<ResolvedInvoice> {
    let raw = store.invoice(invoice)?;
    resolve(store, &raw).with_context(|| format!("invoice {}", invoice.display()))
}

fn renderer(cli: &Cli) -> Result<Renderer> {
    let default = cli.data.join("theme.toml");
    let theme = match &cli.theme {
        Some(path) => Some(path.clone()),
        None => default.is_file().then_some(default),
    };
    let theme = theme
        .map(|p| fs::read_to_string(&p).with_context(|| format!("reading theme {}", p.display())))
        .transpose()?;
    Ok(Renderer::new(&cli.data).with_theme(theme))
}

fn e_invoice(inv: &ResolvedInvoice, locale: &Locale, pdf: Option<(&str, &[u8])>) -> Result<String> {
    let opts = UblOptions {
        payment_terms: Some(locale.payment_note(inv)),
        reverse_charge_reason: Some(locale.vat_reverse_charge.clone()),
        attachment: pdf.map(|(filename, bytes)| Attachment {
            filename,
            mime_code: "application/pdf",
            bytes,
        }),
    };
    Ok(ubl::to_xml(inv, &opts)?)
}

fn write(path: &Path, bytes: &[u8]) -> Result<()> {
    fs::write(path, bytes).with_context(|| format!("writing {}", path.display()))?;
    eprintln!("wrote {}", path.display());
    Ok(())
}
