//! Renders a [`ResolvedInvoice`] to PDF (or PNG for previews) with Typst.
//!
//! Typst runs as a library: the template, the invoice as JSON and an optional
//! theme override are served from memory. Any other file the template asks
//! for (the logo) is read from the data directory, which acts as Typst's
//! project root, so a template can never read outside it.

use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;

use chrono::Datelike;
use invoice_core::ResolvedInvoice;
use serde::Deserialize;
use typst::diag::{FileError, FileResult, SourceDiagnostic};
use typst::foundations::{Bytes, Datetime, Dict, IntoValue};
use typst::syntax::{FileId, RootedPath, Source, VirtualPath, VirtualRoot};
use typst::text::{Font, FontBook};
use typst::utils::LazyHash;
use typst::{Library, LibraryExt, World};
use typst_kit::fonts::FontStore;
use typst_layout::PagedDocument;

/// Built-in templates, embedded in the binary: (path, contents).
const CLASSIC: &[(&str, &str)] = &[
    (
        "/template/classic/invoice.typ",
        include_str!("../../../templates/classic/invoice.typ"),
    ),
    (
        "/template/classic/theme.toml",
        include_str!("../../../templates/classic/theme.toml"),
    ),
    (
        "/template/classic/locale/nl.toml",
        include_str!("../../../templates/classic/locale/nl.toml"),
    ),
];
const MAIN: &str = "/template/classic/invoice.typ";
const DATA: &str = "/__invoice__/data.json";
const THEME: &str = "/__invoice__/theme.toml";

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("template error:\n{0}")]
    Template(String),
    #[error("{0}")]
    Other(String),
}

pub type Result<T> = std::result::Result<T, Error>;

/// Texts from the template's locale that are also needed outside the PDF,
/// e.g. in the e-invoice XML.
#[derive(Debug, Clone, Deserialize)]
pub struct Locale {
    pub months: Vec<String>,
    /// Payment sentence with `{due}`; may contain Typst markup (`*bold*`).
    pub payment: String,
    pub vat_reverse_charge: String,
}

impl Locale {
    pub fn format_date(&self, date: chrono::NaiveDate) -> String {
        let month = &self.months[date.month0() as usize];
        format!("{} {} {}", date.day(), month, date.year())
    }

    /// The payment sentence as plain text, for `PaymentTerms/Note`.
    pub fn payment_note(&self, inv: &ResolvedInvoice) -> String {
        self.payment
            .replace("{due}", &self.format_date(inv.due_date))
            .replace('*', "")
    }
}

pub struct Renderer {
    fonts: FontStore,
    /// Data directory: Typst's project root, for the logo and other assets.
    root: PathBuf,
    /// Optional theme override (TOML with only the values that differ).
    theme: Option<String>,
}

impl Renderer {
    /// Loads system fonts (Verdana on Windows and macOS) with Typst's embedded fonts as fallback.
    pub fn new(root: impl Into<PathBuf>) -> Self {
        let mut fonts = FontStore::new();
        fonts.extend(typst_kit::fonts::system());
        fonts.extend(typst_kit::fonts::embedded());
        Renderer {
            fonts,
            root: root.into(),
            theme: None,
        }
    }

    pub fn with_theme(mut self, theme_toml: Option<String>) -> Self {
        self.theme = theme_toml;
        self
    }

    /// The locale of the built-in template.
    pub fn locale(&self) -> Result<Locale> {
        let theme: toml::Table = toml::from_str(file(&CLASSIC[1]))
            .map_err(|e| Error::Other(format!("theme.toml: {e}")))?;
        let lang = theme.get("lang").and_then(|v| v.as_str()).unwrap_or("nl");
        let path = format!("/template/classic/locale/{lang}.toml");
        let text = CLASSIC
            .iter()
            .find(|(p, _)| *p == path)
            .map(|(_, t)| *t)
            .ok_or_else(|| Error::Other(format!("no locale {lang:?} in the template")))?;
        toml::from_str(text).map_err(|e| Error::Other(format!("{path}: {e}")))
    }

    fn compile(&self, inv: &ResolvedInvoice) -> Result<PagedDocument> {
        let json = serde_json::to_string(inv).map_err(|e| Error::Other(e.to_string()))?;
        let world = InvoiceWorld::new(self, json);
        let result = typst::compile::<PagedDocument>(&world);
        result
            .output
            .map_err(|errors| Error::Template(diagnostics(&errors)))
    }

    pub fn pdf(&self, inv: &ResolvedInvoice) -> Result<Vec<u8>> {
        let doc = self.compile(inv)?;
        let options = typst_pdf::PdfOptions::default();
        typst_pdf::pdf(&doc, &options).map_err(|errors| Error::Template(format!("{errors:?}")))
    }

    /// One PNG per page, at `ppi` pixels per inch.
    pub fn png(&self, inv: &ResolvedInvoice, ppi: f32) -> Result<Vec<Vec<u8>>> {
        let doc = self.compile(inv)?;
        let options = typst_render::RenderOptions {
            pixel_per_pt: (f64::from(ppi) / 72.0).into(),
            ..Default::default()
        };
        doc.pages()
            .iter()
            .map(|page| {
                typst_render::render(page, &options)
                    .encode_png()
                    .map_err(|e| Error::Other(e.to_string()))
            })
            .collect()
    }
}

fn file(entry: &(&str, &'static str)) -> &'static str {
    entry.1
}

fn diagnostics(errors: &[SourceDiagnostic]) -> String {
    errors
        .iter()
        .map(|e| {
            let location = e
                .span
                .id()
                .map(|id| format!("{}: ", id.get().vpath().get_with_slash()))
                .unwrap_or_default();
            let hints: String = e
                .hints
                .iter()
                .map(|h| format!("\n  hint: {}", h.v))
                .collect();
            format!("{location}{}{hints}", e.message)
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn file_id(path: &str) -> FileId {
    let vpath = VirtualPath::new(path).expect("valid virtual path");
    FileId::new(RootedPath::new(VirtualRoot::Project, vpath))
}

struct InvoiceWorld<'a> {
    renderer: &'a Renderer,
    library: LazyHash<Library>,
    main: FileId,
    files: HashMap<FileId, Bytes>,
}

impl<'a> InvoiceWorld<'a> {
    fn new(renderer: &'a Renderer, json: String) -> Self {
        let mut files: HashMap<FileId, Bytes> = CLASSIC
            .iter()
            .map(|(path, text)| (file_id(path), Bytes::from_string(*text)))
            .collect();
        files.insert(file_id(DATA), Bytes::from_string(json));

        let mut inputs = Dict::new();
        inputs.insert("data".into(), DATA.into_value());
        if let Some(theme) = &renderer.theme {
            files.insert(file_id(THEME), Bytes::from_string(theme.clone()));
            inputs.insert("theme".into(), THEME.into_value());
        }

        InvoiceWorld {
            renderer,
            library: LazyHash::new(Library::builder().with_inputs(inputs).build()),
            main: file_id(MAIN),
            files,
        }
    }
}

impl World for InvoiceWorld<'_> {
    fn library(&self) -> &LazyHash<Library> {
        &self.library
    }

    fn book(&self) -> &LazyHash<FontBook> {
        self.renderer.fonts.book()
    }

    fn main(&self) -> FileId {
        self.main
    }

    fn source(&self, id: FileId) -> FileResult<Source> {
        let bytes = self.file(id)?;
        let text = bytes.as_str().map_err(|_| FileError::InvalidUtf8)?;
        Ok(Source::new(id, text.to_owned()))
    }

    fn file(&self, id: FileId) -> FileResult<Bytes> {
        if let Some(bytes) = self.files.get(&id) {
            return Ok(bytes.clone());
        }
        // Anything else (the logo) comes from the data directory
        let path = id
            .get()
            .vpath()
            .realize(&self.renderer.root)
            .map_err(|_| FileError::AccessDenied)?;
        fs::read(&path)
            .map(Bytes::new)
            .map_err(|e| FileError::from_io(e, &path))
    }

    fn font(&self, index: usize) -> Option<Font> {
        self.renderer.fonts.font(index)
    }

    fn today(&self, _offset: Option<typst::foundations::Duration>) -> Option<Datetime> {
        None
    }
}
