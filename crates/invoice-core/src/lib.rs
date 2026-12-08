//! Invoice data model, resolution, VAT calculation and UBL e-invoice output.
//!
//! The flow is: a [`Store`](store::Store) provides the data, [`resolve`]
//! merges it into a [`ResolvedInvoice`] in which every value is final, and
//! renderers (PDF, [`ubl`]) only read that document.

pub mod error;
pub mod model;
pub mod resolve;
pub mod store;
mod toml_date;
pub mod ubl;

pub use error::{Error, Result};
pub use resolve::{ResolvedInvoice, resolve};
pub use store::{FileStore, Store};
