//! Loads the PDFium library from its DLL. Excluded from coverage: keep it
//! to the call itself.

use std::path::Path;

use pdfium_render::prelude::Pdfium;

/// The PDFium library in `dll`, or why it cannot be loaded.
pub(crate) fn load(dll: &Path) -> Result<Pdfium, String> {
    let bindings = Pdfium::bind_to_library(dll)
        .map_err(|error| format!("cannot load {}: {error}", dll.display()))?;
    Ok(Pdfium::new(bindings))
}
