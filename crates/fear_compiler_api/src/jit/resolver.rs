
use std::collections::{HashMap, HashSet};
use std::ffi::{CString, c_void};
use std::sync::{RwLock};

use libloading::Library;

use crate::jit::JitError;

#[derive(Debug)]
struct LoadedLibrary {
    library: Library,
    exports: HashSet<String>,
}

#[derive(Default, Debug)]
pub struct SymbolResolver {
    addresses: RwLock<HashMap<String, usize>>,
    libraries: RwLock<Vec<LoadedLibrary>>,
}

impl SymbolResolver {
    pub fn bind(&self, name: String, address: usize) -> Result<(), JitError> {
        self.addresses
            .write()
            .map_err(|_| "symbol table poisoned")?
            .insert(name, address);

        Ok(())
    }

    pub fn load_library(
        &self,
        library: Library,
        names: &[&str],
    ) -> Result<(), JitError> {
        let exports = names
            .iter()
            .map(|name| (*name).to_owned())
            .collect();

        self.libraries
            .write()
            .map_err(|_| "library table poisoned")?
            .push(LoadedLibrary {
                library,
                exports,
            });

        Ok(())
    }

    pub fn addresses(&self) -> &RwLock<HashMap<String, usize>> {
        &self.addresses
    }

    pub fn resolve_all(&self, symbols: &[&str]) -> Option<()> {
        for sym in symbols {
            self.resolve(sym)?;
        }
        Some(())
    }

    pub fn resolve(&self, name: &str) -> Option<usize> {
        if let Some(&address) = self.addresses.read().ok()?.get(name) {
            return Some(address);
        }

        let name_c = CString::new(name).ok()?;

        let libraries = self.libraries.read().ok()?;

        for loaded in libraries.iter() {
            if !loaded.exports.contains(name) {
                continue;
            }

            let symbol = unsafe {
                loaded.library.get::<*mut c_void>(
                    name_c.as_bytes_with_nul(),
                )
            };

            let Ok(symbol) = symbol else {
                continue;
            };

            let address = *symbol as usize;

            if address == 0 {
                continue;
            }

            drop(libraries);

            // Cache the resolved address.
            self.addresses
                .write()
                .ok()?
                .insert(name.to_owned(), address);

            return Some(address);
        }

        None
    }
}

