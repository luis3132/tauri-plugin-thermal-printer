const COMMANDS: &[&str] = &[
    "print_thermal_printer",
    "list_thermal_printers",
    "test_thermal_printer",
    "get_thermal_printer_status",
];

fn main() {
    tauri_plugin::Builder::new(COMMANDS)
        .android_path("android")
        .ios_path("ios")
        .build();
}
