//! Envío RAW a impresoras térmicas instaladas en Windows.
//!
//! Usamos el spooler de Windows (`winspool`) en modo `RAW`, que es la forma
//! estándar de mandar bytes ESC/POS a una impresora térmica instalada con
//! controlador genérico. No hay red, ni plugins, ni dependencias de alto nivel.

/// Impresora detectada por el sistema operativo.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PrinterInfo {
    pub name: String,
    pub is_default: bool,
}

#[cfg(windows)]
pub fn list_printers() -> std::result::Result<Vec<PrinterInfo>, String> {
    use windows_sys::Win32::Foundation::GetLastError;
    use windows_sys::Win32::Graphics::Printing::{
        EnumPrintersW, GetDefaultPrinterW, PRINTER_ENUM_CONNECTIONS, PRINTER_ENUM_LOCAL,
        PRINTER_INFO_4W,
    };

    unsafe {
        // Nombre de la impresora predeterminada (si hay).
        let mut def_len: u32 = 0;
        let _ = GetDefaultPrinterW(std::ptr::null_mut(), &mut def_len);
        let default_name = if def_len > 0 {
            let mut buf = vec![0u16; def_len as usize];
            if GetDefaultPrinterW(buf.as_mut_ptr(), &mut def_len) != 0 {
                let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
                String::from_utf16_lossy(&buf[..len])
            } else {
                String::new()
            }
        } else {
            String::new()
        };

        let flags = PRINTER_ENUM_LOCAL | PRINTER_ENUM_CONNECTIONS;
        let mut needed: u32 = 0;
        let mut count: u32 = 0;
        // Primera llamada: solo para conocer el tamaño del buffer.
        let _ = EnumPrintersW(
            flags,
            std::ptr::null(),
            4,
            std::ptr::null_mut(),
            0,
            &mut needed,
            &mut count,
        );
        if needed == 0 {
            return Ok(Vec::new());
        }

        let mut buf = vec![0u8; needed as usize];
        if EnumPrintersW(
            flags,
            std::ptr::null(),
            4,
            buf.as_mut_ptr(),
            needed,
            &mut needed,
            &mut count,
        ) == 0
        {
            return Err(format!(
                "No se pudieron listar las impresoras (error {})",
                GetLastError()
            ));
        }

        let infos = std::slice::from_raw_parts(buf.as_ptr() as *const PRINTER_INFO_4W, count as usize);
        let mut out = Vec::with_capacity(infos.len());
        for info in infos {
            if info.pPrinterName.is_null() {
                continue;
            }
            let mut len = 0usize;
            while *info.pPrinterName.add(len) != 0 {
                len += 1;
            }
            let name = String::from_utf16_lossy(std::slice::from_raw_parts(info.pPrinterName, len));
            if name.trim().is_empty() {
                continue;
            }
            let is_default = !default_name.is_empty() && name == default_name;
            out.push(PrinterInfo { name, is_default });
        }

        out.sort_by(|a, b| {
            b.is_default
                .cmp(&a.is_default)
                .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
        });
        out.dedup_by(|a, b| a.name.eq_ignore_ascii_case(&b.name));
        Ok(out)
    }
}

#[cfg(not(windows))]
pub fn list_printers() -> std::result::Result<Vec<PrinterInfo>, String> {
    Ok(Vec::new())
}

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
