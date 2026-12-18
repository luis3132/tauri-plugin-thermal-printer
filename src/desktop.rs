use serde::de::DeserializeOwned;
use std::marker::PhantomData;
use tauri::{plugin::PluginApi, AppHandle, Runtime};

use crate::error::{Error, Result};
use crate::models::*;
use crate::network::{self, NetworkAddress};
use crate::printer_queue::PrinterQueues;
use crate::process::process_print::ProcessPrint;
use crate::process::process_print_test::TestPrinter;
use crate::status;

pub fn init<R: Runtime, C: DeserializeOwned>(
    _app: &AppHandle<R>,
    _api: PluginApi<R, C>,
) -> Result<ThermalPrinter<R>> {
    Ok(ThermalPrinter {
        queues: PrinterQueues::new(),
        runtime: PhantomData,
    })
}

/// Access to the thermal-printer APIs.
pub struct ThermalPrinter<R: Runtime> {
    queues: PrinterQueues,
    runtime: PhantomData<fn() -> R>,
}

impl<R: Runtime> ThermalPrinter<R> {
    pub fn list_thermal_printers(&self) -> Result<Vec<PrinterInfo>> {
        #[cfg(target_os = "windows")]
        {
            let printer =
                crate::desktop_printers::windows::get_printers_info_win().map_err(|err| {
                    let err_msg = format!("Error getting printers info: {}", err);
                    log::error!("{}", err_msg);
                    Error::Io(std::io::Error::other(err_msg))
                })?;
            Ok(printer)
        }
        #[cfg(not(target_os = "windows"))]
        {
            let printer = crate::desktop_printers::unix_base::get_printers_info()?;
            Ok(printer)
        }
    }

    pub fn print_thermal_printer(&self, print_job_request: PrintJobRequest) -> Result<()> {
        let mut process_print = ProcessPrint::new();
        let data = process_print
            .generate_document(&print_job_request)
            .map_err(|err| {
                log::error!("Error generating document: {}", err);
                Error::Io(std::io::Error::new(std::io::ErrorKind::InvalidInput, err))
            })?;
        self.print_raw_data(&print_job_request.printer, &data)
    }

    pub fn test_thermal_printer(&self, print_job_request: TestPrintRequest) -> Result<()> {
        let mut process_print = TestPrinter::new();
        let data = process_print
            .generate_test_document(&print_job_request)
            .map_err(|err| {
                log::error!("Error generating test document: {}", err);
                Error::Io(std::io::Error::new(std::io::ErrorKind::InvalidInput, err))
            })?;
        self.print_raw_data(&print_job_request.printer_info.printer, &data)
    }

    /// Asks the printer itself, so it only works with a direct connection: for the system's
    /// printers, all there is is the `status` from [`Self::list_thermal_printers`].
    pub fn get_thermal_printer_status(&self, printer: &str) -> Result<PrinterStatus> {
        let Some(address) = NetworkAddress::parse(printer) else {
            return Err(Error::Io(std::io::Error::new(
                std::io::ErrorKind::Unsupported,
                format!(
                    "Only printers used directly over the network (\"host:port\") can report \
                     their status, and '{printer}' is a system printer"
                ),
            )));
        };
        let _turn = self.queues.wait_turn(printer)?;
        Ok(status::interpret(network::read_status(&address)?)?)
    }

    /// `printer` is the name of a system printer, or `host:port` to print directly over
    /// the network.
    fn print_raw_data(&self, printer: &str, data: &[u8]) -> Result<()> {
        let result = match NetworkAddress::parse(printer) {
            Some(address) => self
                .queues
                .wait_turn(printer)
                .and_then(|_turn| network::print(&address, data)),
            None => print_to_system_printer(printer, data),
        };
        result.map_err(|err| {
            log::error!("Error printing raw data: {}", err);
            Error::Io(err)
        })
    }
}

fn print_to_system_printer(printer: &str, data: &[u8]) -> std::io::Result<()> {
    #[cfg(target_os = "windows")]
    return crate::desktop_printers::windows::print_raw_data_win(printer, data);
    #[cfg(not(target_os = "windows"))]
    return crate::desktop_printers::unix_base::print_raw_data(printer, data);
}
