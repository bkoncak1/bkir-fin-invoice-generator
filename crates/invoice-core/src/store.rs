//! Where invoice data comes from and where issued invoices go.
//!
//! [`Store`] is the seam for other backends (SQLite, a web database).
//! [`FileStore`] reads the TOML layout of a data directory:
//!
//! ```text
//! <data>/seller.toml
//! <data>/services.toml            optional
//! <data>/customers/<id>.toml
//! <data>/quotes/<any name>.toml   found by its `id`
//! <data>/invoices/<number>.toml
//! <data>/issued/<number>/         written by `issue`, never overwritten
//! ```

use std::fs;
use std::path::{Path, PathBuf};

use serde::de::DeserializeOwned;

use crate::error::{Error, Result};
use crate::model::{Customer, Invoice, Quote, Seller, Services};

/// A file that belongs to an issued invoice, e.g. `invoice.pdf`.
pub struct IssuedFile<'a> {
    pub name: &'a str,
    pub bytes: &'a [u8],
}

pub trait Store {
    fn seller(&self) -> Result<Seller>;
    fn services(&self) -> Result<Services>;
    fn customer(&self, id: &str) -> Result<Customer>;
    fn quote(&self, id: &str) -> Result<Quote>;
    /// Raw bytes of an asset such as the logo, by its path in the data.
    fn asset(&self, path: &str) -> Result<Vec<u8>>;
    fn is_issued(&self, number: &str) -> Result<bool>;
    /// Stores the files of an issued invoice. Fails if the number was issued before.
    fn issue(&self, number: &str, files: &[IssuedFile]) -> Result<String>;
}

/// Reads TOML files from a data directory.
pub struct FileStore {
    root: PathBuf,
}

impl FileStore {
    pub fn new(root: impl Into<PathBuf>) -> Self {
        FileStore { root: root.into() }
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    /// Loads an invoice from a path, or from `invoices/<name>[.toml]` in the data directory.
    pub fn invoice(&self, name_or_path: &Path) -> Result<Invoice> {
        // Append ".toml" rather than using with_extension: "vb-26.001.1" has no extension
        let mut with_toml = name_or_path.as_os_str().to_owned();
        with_toml.push(".toml");
        let candidates = [
            name_or_path.to_path_buf(),
            self.root.join("invoices").join(name_or_path),
            self.root.join("invoices").join(with_toml),
        ];
        let path = candidates.iter().find(|p| p.is_file()).ok_or_else(|| {
            Error::NotFound(format!("invoice not found: {}", name_or_path.display()))
        })?;
        read_toml(path)
    }

    fn issued_dir(&self, number: &str) -> PathBuf {
        self.root.join("issued").join(safe_file_name(number))
    }
}

impl Store for FileStore {
    fn seller(&self) -> Result<Seller> {
        read_toml(&self.root.join("seller.toml"))
    }

    fn services(&self) -> Result<Services> {
        let path = self.root.join("services.toml");
        if path.is_file() {
            read_toml(&path)
        } else {
            Ok(Services::new())
        }
    }

    fn customer(&self, id: &str) -> Result<Customer> {
        let path = self
            .root
            .join("customers")
            .join(format!("{}.toml", safe_file_name(id)));
        let found = if path.is_file() {
            Some(read_toml::<Customer>(&path)?)
        } else {
            find_by_id(&self.root.join("customers"), id, |c: &Customer| {
                c.id.as_deref()
            })?
        };
        let mut customer = found.ok_or_else(|| {
            Error::NotFound(format!(
                "customer {id:?} not found in {}",
                self.root.join("customers").display()
            ))
        })?;
        customer.id.get_or_insert_with(|| id.to_owned());
        Ok(customer)
    }

    fn quote(&self, id: &str) -> Result<Quote> {
        find_by_id(&self.root.join("quotes"), id, |q: &Quote| {
            Some(q.id.as_str())
        })?
        .ok_or_else(|| {
            Error::NotFound(format!(
                "quote {id:?} not found in {}",
                self.root.join("quotes").display()
            ))
        })
    }

    fn asset(&self, path: &str) -> Result<Vec<u8>> {
        let full = self
            .root
            .join(path.replace('\\', "/").trim_start_matches('/'));
        fs::read(&full).map_err(|e| Error::io(full, e))
    }

    fn is_issued(&self, number: &str) -> Result<bool> {
        Ok(self.issued_dir(number).exists())
    }

    fn issue(&self, number: &str, files: &[IssuedFile]) -> Result<String> {
        let dir = self.issued_dir(number);
        let parent = dir.parent().expect("issued dir has a parent");
        fs::create_dir_all(parent).map_err(|e| Error::io(parent, e))?;
        // create_dir (not _all) fails if the directory exists: a number is issued once
        match fs::create_dir(&dir) {
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
                return Err(Error::AlreadyIssued(number.to_owned()));
            }
            r => r.map_err(|e| Error::io(&dir, e))?,
        }
        for file in files {
            let path = dir.join(file.name);
            fs::write(&path, file.bytes).map_err(|e| Error::io(path, e))?;
        }
        Ok(dir.display().to_string())
    }
}

pub(crate) fn read_toml<T: DeserializeOwned>(path: &Path) -> Result<T> {
    let text = fs::read_to_string(path).map_err(|e| Error::io(path, e))?;
    toml::from_str(&text).map_err(|e| Error::Parse {
        path: path.to_owned(),
        message: e.to_string(),
    })
}

/// Finds the TOML file in `dir` whose id (as returned by `id_of`) equals `id`.
fn find_by_id<T: DeserializeOwned>(
    dir: &Path,
    id: &str,
    id_of: impl Fn(&T) -> Option<&str>,
) -> Result<Option<T>> {
    let Ok(entries) = fs::read_dir(dir) else {
        return Ok(None);
    };
    let mut paths: Vec<PathBuf> = entries
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().is_some_and(|x| x == "toml"))
        .collect();
    paths.sort();
    for path in paths {
        let item: T = read_toml(&path)?;
        if id_of(&item) == Some(id) {
            return Ok(Some(item));
        }
    }
    Ok(None)
}

/// Makes a string safe as a file name on Windows, macOS and Linux.
pub fn safe_file_name(s: &str) -> String {
    s.chars()
        .map(|c| {
            if matches!(c, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*') || c.is_control() {
                '_'
            } else {
                c
            }
        })
        .collect::<String>()
        .trim_end_matches(['.', ' '])
        .to_owned()
}
