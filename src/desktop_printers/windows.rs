use std::ffi::OsStr;
use std::io::{Error, ErrorKind};
use std::os::windows::ffi::OsStrExt;
use std::ptr;
use winapi::shared::minwindef::{DWORD, LPVOID};
use winapi::shared::winerror::ERROR_INSUFFICIENT_BUFFER;
use winapi::um::winnt::{HANDLE, LPWSTR};
use winapi::um::winspool::*;

use crate::PrinterInfo;

fn get_interface_type(port_name: &str) -> String {
    if port_name.starts_with("IP_") || port_name.contains(':') || port_name.starts_with("WSD") {
        "Network".to_string()
    } else if port_name.starts_with("USB") {
        "USB".to_string()
    } else if port_name.starts_with("LPT") {
        "Parallel".to_string()
    } else if port_name.starts_with("COM") {
        "Serial".to_string()
    } else if port_name.eq_ignore_ascii_case("FILE:") {
        "File".to_string()
    } else {
        "Other".to_string()
    }
}

/// Text for each `PRINTER_STATUS_*` bit, most important first: what stops the printer,
/// then what needs attention, then what it is doing.
const STATUS_BY_PRIORITY: &[(DWORD, &str)] = &[
    (PRINTER_STATUS_OFFLINE, "Offline"),
    (PRINTER_STATUS_NOT_AVAILABLE, "Not Available"),
    (PRINTER_STATUS_SERVER_UNKNOWN, "Server Unknown"),
    (PRINTER_STATUS_PAPER_JAM, "Paper Jam"),
    (PRINTER_STATUS_PAPER_OUT, "Paper Out"),
    (PRINTER_STATUS_DOOR_OPEN, "Offline"),
    (PRINTER_STATUS_PAPER_PROBLEM, "Paper Problem"),
    (PRINTER_STATUS_OUTPUT_BIN_FULL, "Output Bin Full"),
    (PRINTER_STATUS_NO_TONER, "No Toner"),
    (PRINTER_STATUS_OUT_OF_MEMORY, "Out of Memory"),
    (PRINTER_STATUS_PAGE_PUNT, "Page Punt"),
    (PRINTER_STATUS_USER_INTERVENTION, "User Intervention"),
    // After the specific causes above, which usually come with it.
    (PRINTER_STATUS_ERROR, "Error"),
    (PRINTER_STATUS_PENDING_DELETION, "Pending Deletion"),
    (PRINTER_STATUS_PAUSED, "Paused"),
    (PRINTER_STATUS_MANUAL_FEED, "Manual Feed"),
    (PRINTER_STATUS_PRINTING, "Printing"),
    (PRINTER_STATUS_PROCESSING, "Processing"),
    (PRINTER_STATUS_BUSY, "Printing"),
    (PRINTER_STATUS_IO_ACTIVE, "IO Active"),
    (PRINTER_STATUS_INITIALIZING, "Initializing"),
    (PRINTER_STATUS_WARMING_UP, "Warming Up"),
    (PRINTER_STATUS_WAITING, "Waiting"),
    (PRINTER_STATUS_TONER_LOW, "Toner Low"),
];

/// `Status` is a bit mask: several conditions can be set at once, and the most
/// important one is reported.
pub(crate) fn status_text(status: DWORD) -> &'static str {
    if status == 0 {
        return "Idle";
    }
    STATUS_BY_PRIORITY
        .iter()
        .find(|(bit, _)| status & bit != 0)
        .map_or("Unknown", |(_, text)| text)
}

pub fn get_printers_info_win() -> std::io::Result<Vec<PrinterInfo>> {
    // Impresoras instaladas en el equipo y compartidas en red a las que el usuario se
    // ha conectado.
    const FLAGS: DWORD = PRINTER_ENUM_LOCAL | PRINTER_ENUM_CONNECTIONS;
    const LEVEL: DWORD = 2; // PRINTER_INFO_2

    let mut needed: DWORD = 0;
    let mut returned: DWORD = 0;

    // Primera llamada para obtener el tamaño necesario. Lo normal es que falle con
    // ERROR_INSUFFICIENT_BUFFER; si no falla, no hay impresoras.
    let result = unsafe {
        EnumPrintersW(
            FLAGS,
            ptr::null_mut(),
            LEVEL,
            ptr::null_mut(),
            0,
            &mut needed,
            &mut returned,
        )
    };
    if result != 0 {
        return Ok(Vec::new());
    }
    let err = Error::last_os_error();
    if err.raw_os_error() != Some(ERROR_INSUFFICIENT_BUFFER as i32) {
        return Err(err);
    }

    // `u64` y no `u8`: Windows escribe en el buffer structs con punteros, que necesitan
    // esa alineación.
    let mut buffer: Vec<u64> = vec![0; (needed as usize).div_ceil(size_of::<u64>())];

    let result = unsafe {
        EnumPrintersW(
            FLAGS,
            ptr::null_mut(),
            LEVEL,
            buffer.as_mut_ptr().cast(),
            needed,
            &mut needed,
            &mut returned,
        )
    };
    if result == 0 {
        return Err(Error::last_os_error());
    }

    let required = (returned as usize).saturating_mul(size_of::<PRINTER_INFO_2W>());
    let available = size_of_val(buffer.as_slice());
    if available < required {
        return Err(Error::new(
            ErrorKind::InvalidData,
            format!(
                "Buffer too small: have {} bytes, need {} for {} printers",
                available, required, returned
            ),
        ));
    }

    // Safety: the buffer is aligned for PRINTER_INFO_2W, holds at least `returned` of
    // them (checked above) and outlives the slice and the strings it points to.
    let infos = unsafe {
        std::slice::from_raw_parts(buffer.as_ptr().cast::<PRINTER_INFO_2W>(), returned as usize)
    };

    let printers: Vec<PrinterInfo> = infos
        .iter()
        .map(|info| {
            let port_name = wide_to_string(info.pPortName);
            PrinterInfo {
                name: wide_to_string(info.pPrinterName),
                interface_type: get_interface_type(&port_name),
                identifier: port_name,
                status: status_text(info.Status).to_string(),
            }
        })
        .collect();

    log::debug!("Found {} printers", printers.len());
    log::debug!("Printers info: {:#?}", printers);

    Ok(printers)
}

fn wide_to_string(wide: LPWSTR) -> String {
    if wide.is_null() {
        return String::new();
    }
    unsafe {
        // Safety: cap the search length to prevent unbounded reads if the
        // WinAPI returns a string without a null terminator due to corruption.
        const MAX_STRING_LEN: usize = 4096;
        let len = (0..MAX_STRING_LEN)
            .take_while(|&i| *wide.add(i) != 0)
            .count();
        let slice = std::slice::from_raw_parts(wide, len);
        String::from_utf16_lossy(slice)
    }
}

fn to_wide(text: &str) -> Vec<u16> {
    OsStr::new(text)
        .encode_wide()
        .chain(std::iter::once(0))
        .collect()
}

/// Open printer handle, closed on drop. `return Err(Error::last_os_error())` reads the
/// error before the drop runs, so closing the printer cannot overwrite it.
struct PrinterHandle(HANDLE);

impl PrinterHandle {
    fn open(printer_name: &str) -> std::io::Result<Self> {
        let mut name = to_wide(printer_name);
        let mut handle: HANDLE = ptr::null_mut();
        if unsafe { OpenPrinterW(name.as_mut_ptr(), &mut handle, ptr::null_mut()) } == 0 {
            return Err(Error::last_os_error());
        }
        Ok(Self(handle))
    }

    /// Sends `data` as a single page of the document already started.
    fn write_page(&self, data: &[u8]) -> std::io::Result<()> {
        if unsafe { StartPagePrinter(self.0) } == 0 {
            return Err(Error::last_os_error());
        }

        let result = write_fully(data, |rest| {
            let len = DWORD::try_from(rest.len()).unwrap_or(DWORD::MAX);
            let mut written: DWORD = 0;
            let ok = unsafe { WritePrinter(self.0, rest.as_ptr() as LPVOID, len, &mut written) };
            if ok == 0 {
                return Err(Error::last_os_error());
            }
            Ok(written as usize)
        });

        // `result` already holds the write error, if any.
        if unsafe { EndPagePrinter(self.0) } == 0 {
            log::warn!("EndPagePrinter failed: {}", Error::last_os_error());
        }
        result
    }
}

impl Drop for PrinterHandle {
    fn drop(&mut self) {
        unsafe { ClosePrinter(self.0) };
    }
}

/// Calls `write`, which returns how many bytes it accepted, until all of `data` is
/// written. Accepting nothing is an error: the rest of the job would be lost.
pub(crate) fn write_fully(
    data: &[u8],
    mut write: impl FnMut(&[u8]) -> std::io::Result<usize>,
) -> std::io::Result<()> {
    let mut sent = 0;
    while sent < data.len() {
        match write(&data[sent..])? {
            0 => {
                return Err(Error::new(
                    ErrorKind::WriteZero,
                    format!("The printer accepted only {} of {} bytes", sent, data.len()),
                ))
            }
            n => sent += n,
        }
    }
    Ok(())
}

pub fn print_raw_data_win(printer_name: &str, data: &[u8]) -> std::io::Result<()> {
    log::debug!(
        "Sending raw data to printer '{}' ({} bytes)",
        printer_name,
        data.len()
    );

    let printer = PrinterHandle::open(printer_name)?;

    // Preparar información del documento
    let mut doc_name = to_wide("Raw Print Job");
    let mut data_type = to_wide("RAW");
    let mut doc_info = DOC_INFO_1W {
        pDocName: doc_name.as_mut_ptr(),
        pOutputFile: ptr::null_mut(),
        pDatatype: data_type.as_mut_ptr(),
    };

    let job_id = unsafe { StartDocPrinterW(printer.0, 1, &mut doc_info as *mut _ as *mut _) };
    if job_id == 0 {
        return Err(Error::last_os_error());
    }
    log::debug!("Started print job {}", job_id);

    let result = printer.write_page(data);

    // El documento se cierra también si la escritura falló; `result` ya guarda ese error.
    if unsafe { EndDocPrinter(printer.0) } == 0 {
        log::warn!("EndDocPrinter failed: {}", Error::last_os_error());
    }

    if result.is_ok() {
        log::debug!("Successfully completed print job on '{}'", printer_name);
    }
    result
}
