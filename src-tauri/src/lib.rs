pub mod commands;
pub mod error;
pub mod git;
pub mod recent;
pub mod state;
pub mod watcher;

use tauri::Manager;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            let file = commands::recent_file(app.handle());
            app.manage(state::AppState::new(file));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::open_repo,
            commands::initial_repo,
            commands::recent_list,
            commands::recent_remove,
            commands::watch_repo,
            commands::status,
            commands::commit,
            commands::last_commit_message,
            commands::rollback,
            commands::add_to_vcs,
            commands::delete_unversioned,
            commands::file_content,
            commands::log_load,
            commands::log_page,
            commands::log_find,
            commands::commit_files,
            commands::reset,
            commands::checkout_revision,
            commands::authors,
            commands::list_branches,
            commands::head_info,
            commands::remotes,
            commands::checkout,
            commands::create_branch,
            commands::delete_branch,
            commands::rename_branch,
            commands::merge,
            commands::fetch,
            commands::pull,
            commands::push,
            commands::outgoing,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
