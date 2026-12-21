mod commands;
mod formatting;
mod gvc;
mod i18n;
mod messages;
mod model;
mod payments;
mod plausibility;
mod rules;
mod scanner;
mod schema;
mod statement_gen;
mod statements;
mod validator;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let builder = tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_process::init());

    #[cfg(desktop)]
    let builder = builder.plugin(tauri_plugin_updater::Builder::new().build());

    builder
        .setup(|app| {
            if cfg!(debug_assertions) {
                app.handle().plugin(
                    tauri_plugin_log::Builder::default()
                        .level(log::LevelFilter::Info)
                        .build(),
                )?;
            }
            Ok(())
        })
        .manage(commands::RunState::default())
        .invoke_handler(tauri::generate_handler![
            commands::start_validation,
            commands::cancel_validation,
            commands::write_text_file,
            commands::save_formatted,
            commands::validate_edited,
            commands::save_edited,
            commands::preview_statements,
            commands::generate_statements,
            commands::read_formatted,
            commands::read_payment_summary,
            commands::gvc_status,
            commands::schema_status,
            commands::import_schemas,
            commands::open_schema_dir,
            commands::open_url,
            commands::is_portable
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
