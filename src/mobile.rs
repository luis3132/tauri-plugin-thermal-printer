use base64::{engine::general_purpose::STANDARD, Engine as _};
use serde::de::DeserializeOwned;
use tauri::{
    plugin::{PluginApi, PluginHandle},
    AppHandle, Runtime,
};

use crate::error::{Error, Result};
use crate::models::*;
use crate::printer_queue::PrinterQueues;
use crate::process::process_print::ProcessPrint;
use crate::process::process_print_test::TestPrinter;

#[derive(Debug, serde::Deserialize)]
pub struct PrintersResponse {
    pub printers: Vec<PrinterInfo>,
}

#[derive(Debug, serde::Serialize)]
struct PrintRawRequest {
    identifier: String,
    /// Final ESC/POS payload, Base64-encoded for a compact bridge transport.
    /// The Kotlin side decodes it back to the exact same bytes before sending.
    data: String,
}

#[cfg(target_os = "ios")]
tauri::ios_plugin_binding!(init_plugin_thermal_printer);

// initializes the Kotlin or Swift plugin classes
pub fn init<R: Runtime, C: DeserializeOwned>(
    _app: &AppHandle<R>,
    api: PluginApi<R, C>,
) -> Result<ThermalPrinter<R>> {
    #[cfg(target_os = "android")]
    let handle =
        api.register_android_plugin("com.luis3132.thermal_printer", "Thermal_Printer_Plugin")?;
    #[cfg(target_os = "ios")]
    let handle = api.register_ios_plugin(init_plugin_thermal_printer)?;
    Ok(ThermalPrinter {
        handle,
        queues: PrinterQueues::new(),
    })
}

/// Access to the thermal-printer APIs.
pub struct ThermalPrinter<R: Runtime> {
    handle: PluginHandle<R>,
    queues: PrinterQueues,
}

impl<R: Runtime> ThermalPrinter<R> {
    pub fn list_thermal_printers(&self) -> Result<Vec<PrinterInfo>> {
        log::debug!("Listing thermal printers");
        let response: PrintersResponse =
            self.handle.run_mobile_plugin("list_thermal_printers", ())?;
        Ok(response.printers)
    }

    pub fn print_thermal_printer(&self, print_job_request: PrintJobRequest) -> Result<()> {
        let data = ProcessPrint::new()
            .generate_document(&print_job_request)
            .map_err(|e| Error::Io(std::io::Error::new(std::io::ErrorKind::InvalidInput, e)))?;
        self.print_raw_data(print_job_request.printer, &data)
    }

    pub fn test_thermal_printer(&self, print_job_request: TestPrintRequest) -> Result<()> {
        let data = TestPrinter::new()
            .generate_test_document(&print_job_request)
            .map_err(|e| Error::Io(std::io::Error::new(std::io::ErrorKind::InvalidInput, e)))?;
        self.print_raw_data(print_job_request.printer_info.printer, &data)
    }

    fn print_raw_data(&self, identifier: String, data: &[u8]) -> Result<()> {
        // Held until the job finishes.
        let _turn = self.queues.wait_turn(&identifier)?;

        #[cfg(target_os = "android")]
        if let Some(address) = crate::network::NetworkAddress::parse(&identifier) {
            return Ok(crate::network::print(&address, data)?);
        }

        let _: () = self.handle.run_mobile_plugin(
            "print_raw_data",
            PrintRawRequest {
                identifier,
                data: STANDARD.encode(data),
            },
        )?;
        Ok(())
    }
}
