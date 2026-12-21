// Each code module follows a `qr/{mod.rs, qr.rs, qr_size.rs, ...}` layout, so the
// inner module shares the outer one's name by design.
#![allow(clippy::module_inception)]

use tauri::{
    plugin::{Builder, TauriPlugin},
    Manager, Runtime,
};

pub use models::*;

#[cfg(desktop)]
mod desktop;
#[cfg(mobile)]
mod mobile;

mod commands;
mod commands_esc_pos;
#[cfg(desktop)]
mod desktop_printers;
mod error;
mod models;
#[cfg(not(target_os = "ios"))]
mod network;
mod printer_queue;
mod process;
mod status;

#[cfg(test)]
mod test;

pub use commands::*;

#[cfg(desktop)]
use desktop::ThermalPrinter;
#[cfg(mobile)]
use mobile::ThermalPrinter;

/// Extensions to [`tauri::App`], [`tauri::AppHandle`] and [`tauri::Window`] to access the thermal-printer APIs.
pub trait ThermalPrinterExt<R: Runtime> {
    fn thermal_printer(&self) -> &ThermalPrinter<R>;
}

impl<R: Runtime, T: Manager<R>> crate::ThermalPrinterExt<R> for T {
    fn thermal_printer(&self) -> &ThermalPrinter<R> {
        self.state::<ThermalPrinter<R>>().inner()
    }
}

/// Initializes the plugin.
pub fn init<R: Runtime>() -> TauriPlugin<R> {
    Builder::new("thermal-printer")
        .invoke_handler(tauri::generate_handler![
            commands::print_thermal_printer,
            commands::list_thermal_printers,
            commands::test_thermal_printer,
            commands::get_thermal_printer_status
        ])
        .setup(|app, api| {
            #[cfg(mobile)]
            let thermal_printer = mobile::init(app, api)?;
            #[cfg(desktop)]
            let thermal_printer = desktop::init(app, api)?;
            app.manage(thermal_printer);
            Ok(())
        })
        .build()
}
