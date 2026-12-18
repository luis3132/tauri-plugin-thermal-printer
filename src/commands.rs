use tauri::{command, AppHandle, Runtime};

use crate::error::{Error, Result};
use crate::models::*;
use crate::ThermalPrinterExt;

/// Runs blocking work on the runtime's blocking thread pool.
///
/// Printing and listing wait on external processes, the Windows spooler or the native
/// mobile plugin, sometimes for many seconds. Doing that directly in an `async` command
/// would hold one of the async worker threads shared with the rest of the app.
pub(crate) async fn run_blocking<T, F>(work: F) -> Result<T>
where
    T: Send + 'static,
    F: FnOnce() -> Result<T> + Send + 'static,
{
    tauri::async_runtime::spawn_blocking(work)
        .await
        .map_err(|err| {
            log::error!("Printer task failed: {}", err);
            Error::Io(std::io::Error::other(format!(
                "Printer task failed: {}",
                err
            )))
        })?
}

#[command]
pub async fn print_thermal_printer<R: Runtime>(
    app: AppHandle<R>,
    print_job_request: PrintJobRequest,
) -> Result<()> {
    run_blocking(move || {
        app.thermal_printer()
            .print_thermal_printer(print_job_request)
    })
    .await
}

#[command]
pub async fn list_thermal_printers<R: Runtime>(app: AppHandle<R>) -> Result<Vec<PrinterInfo>> {
    run_blocking(move || app.thermal_printer().list_thermal_printers()).await
}

#[command]
pub async fn test_thermal_printer<R: Runtime>(
    app: AppHandle<R>,
    print_test_request: TestPrintRequest,
) -> Result<()> {
    run_blocking(move || {
        app.thermal_printer()
            .test_thermal_printer(print_test_request)
    })
    .await
}

#[command]
pub async fn get_thermal_printer_status<R: Runtime>(
    app: AppHandle<R>,
    printer: String,
) -> Result<PrinterStatus> {
    run_blocking(move || app.thermal_printer().get_thermal_printer_status(&printer)).await
}
