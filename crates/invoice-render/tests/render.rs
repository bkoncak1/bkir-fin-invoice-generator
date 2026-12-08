//! Renders the example invoices; works without Verdana (falls back to embedded fonts).

use std::path::{Path, PathBuf};

use invoice_core::{FileStore, resolve};
use invoice_render::Renderer;

fn examples() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples")
}

#[test]
fn renders_examples_to_pdf_and_png() {
    let store = FileStore::new(examples());
    let renderer = Renderer::new(examples());
    for name in ["vb-26.001.1", "vb-26.001.2"] {
        let inv = resolve(&store, &store.invoice(Path::new(name)).unwrap()).unwrap();
        let pdf = renderer.pdf(&inv).unwrap();
        assert!(pdf.starts_with(b"%PDF"), "{name}");
        let pages = renderer.png(&inv, 36.0).unwrap();
        assert_eq!(pages.len(), 1, "{name} fits on one page");
    }
}

#[test]
fn locale_payment_note_is_plain_text() {
    let store = FileStore::new(examples());
    let inv = resolve(&store, &store.invoice(Path::new("vb-26.001.1")).unwrap()).unwrap();
    let note = Renderer::new(examples()).locale().unwrap().payment_note(&inv);
    assert_eq!(note, "Deze factuur gaarne betalen vóór 9 december 2026. Bij betaling s.v.p. factuurnummer vermelden.");
}

#[test]
fn theme_override_is_applied() {
    let store = FileStore::new(examples());
    let inv = resolve(&store, &store.invoice(Path::new("vb-26.001.1")).unwrap()).unwrap();
    let base = Renderer::new(examples()).png(&inv, 36.0).unwrap();
    let themed = Renderer::new(examples())
        .with_theme(Some("[colors]\naccent = \"#FF0000\"\n".to_owned()))
        .png(&inv, 36.0)
        .unwrap();
    assert_ne!(base, themed);
}
