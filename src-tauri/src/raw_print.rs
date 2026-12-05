//! Envío RAW a impresoras térmicas instaladas en Windows.
//!
//! Usamos el spooler de Windows (`winspool`) en modo `RAW`, que es la forma
//! estándar de mandar bytes ESC/POS a una impresora térmica instalada con
//! controlador genérico. No hay red, ni plugins, ni dependencias de alto nivel.

#[cfg(windows)]
pub fn print_raw(printer_name: &str, bytes: &[u8]) -> std::result::Result<(), String> {
    use windows_sys::Win32::Foundation::GetLastError;
    use windows_sys::Win32::Graphics::Printing::{
        ClosePrinter, EndDocPrinter, EndPagePrinter, OpenPrinterW, StartDocPrinterW,
        StartPagePrinter, WritePrinter, DOC_INFO_1W, PRINTER_HANDLE,
    };

    if printer_name.trim().is_empty() {
        return Err("No se configuró el nombre de la impresora térmica".into());
    }

    unsafe {
        let name: Vec<u16> = printer_name
            .encode_utf16()
            .chain(std::iter::once(0))
            .collect();
        let mut handle = PRINTER_HANDLE::default();
        if OpenPrinterW(name.as_ptr(), &mut handle, std::ptr::null()) == 0 {
            return Err(format!(
                "No se pudo abrir la impresora «{printer_name}» (error {})",
                GetLastError()
            ));
        }

        struct Handle(PRINTER_HANDLE);
        impl Drop for Handle {
            fn drop(&mut self) {
                unsafe {
                    let _ = ClosePrinter(self.0);
                }
            }
        }
        let handle = Handle(handle);

        let mut doc_name: Vec<u16> = "Ticket VYRA"
            .encode_utf16()
            .chain(std::iter::once(0))
            .collect();
        let mut datatype: Vec<u16> = "RAW".encode_utf16().chain(std::iter::once(0)).collect();
        let info = DOC_INFO_1W {
            pDocName: doc_name.as_mut_ptr(),
            pOutputFile: std::ptr::null_mut(),
            pDatatype: datatype.as_mut_ptr(),
        };
        if StartDocPrinterW(handle.0, 1, &info) == 0 {
            return Err(format!(
                "No se pudo iniciar el trabajo de impresión (error {})",
                GetLastError()
            ));
        }

        // Si algo falla después de StartDoc, hay que cerrar el documento.
        struct Doc(PRINTER_HANDLE);
        impl Drop for Doc {
            fn drop(&mut self) {
                unsafe {
                    let _ = EndDocPrinter(self.0);
                }
            }
        }
        let doc = Doc(handle.0);

        if StartPagePrinter(handle.0) == 0 {
            return Err(format!(
                "No se pudo iniciar la página (error {})",
                GetLastError()
            ));
        }

        let mut written: u32 = 0;
        let ok = WritePrinter(
            handle.0,
            bytes.as_ptr() as *const std::ffi::c_void,
            bytes.len() as u32,
            &mut written,
        );
        let _ = EndPagePrinter(handle.0);

        if ok == 0 {
            return Err(format!(
                "No se pudo escribir en la impresora (error {})",
                GetLastError()
            ));
        }
        if written as usize != bytes.len() {
            return Err(format!(
                "La impresora solo recibió {written} de {} bytes",
                bytes.len()
            ));
        }

        drop(doc); // EndDocPrinter antes de cerrar el handle
        Ok(())
    }
}

#[cfg(not(windows))]
pub fn print_raw(_printer_name: &str, _bytes: &[u8]) -> std::result::Result<(), String> {
    Err("La impresión RAW ESC/POS solo está disponible en Windows".into())
}

#[cfg(test)]
mod tests {
    #[test]
    fn nombre_vacio_no_intenta_imprimir() {
        let err = super::print_raw("   ", b"ticket").unwrap_err();
        assert!(err.contains("nombre de la impresora"));
    }
}
