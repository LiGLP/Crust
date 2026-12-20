// Noch kein Browser-Backend: Das Fenster zeigt nur das UI aus ../frontend.
#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .run(tauri::generate_context!())
        .expect("Crust konnte nicht gestartet werden");
}
