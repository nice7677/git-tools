pub mod cli;
pub mod commands;
pub mod commands_history;
pub mod commands_irebase;
pub mod commands_partial;
pub mod commands_trust;
pub mod config_file;
pub mod encoding;
pub mod error;
pub mod git;
pub mod recent;
pub mod state;
pub mod trust;
pub mod watcher;
pub mod window_router;

use tauri::Manager;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        // must be the first plugin: a second `git-tools <path>` launch hands its arguments to us and exits
        .plugin(tauri_plugin_single_instance::init(|app, argv, cwd| {
            let args: Vec<String> = argv.into_iter().skip(1).collect();
            match cli::repo_arg(&args, std::path::Path::new(&cwd)) {
                Some(path) => commands::route_repo(app, path),
                None => {
                    if let Some(w) = app.webview_windows().into_values().next() {
                        let _ = w.unminimize();
                        let _ = w.show();
                        let _ = w.set_focus();
                    }
                }
            }
        }))
        .plugin(tauri_plugin_dialog::init())
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::Destroyed = event {
                commands::forget_window(window.app_handle(), window.label());
            }
        })
        .setup(|app| {
            let file = commands::recent_file(app.handle());
            let state = state::AppState::new(file);
            let trust = state.trust.clone();
            git::runner::set_trust(move |repo| trust.get(repo) == trust::Trust::Trusted);
            app.manage(state);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::open_repo,
            commands_trust::trust_state,
            commands_trust::trust_set,
            commands::initial_repo,
            commands::recent_list,
            commands::recent_remove,
            commands::watch_repo,
            commands::unwatch_repo,
            commands::focus_repo_window,
            commands::install_cli,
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
            commands::operation_state,
            commands::merge_message,
            commands::continue_op,
            commands::abort_op,
            commands::skip_op,
            commands::rebase,
            commands::cherry_pick,
            commands::revert,
            commands::conflict_versions,
            commands::conflict_sides,
            commands::resolve_conflict,
            commands::accept_side,
            commands::stash_list,
            commands::stash_save,
            commands::stash_apply,
            commands::stash_drop,
            commands::stash_clear,
            commands::stash_files,
            commands::list_tags,
            commands::create_tag,
            commands::delete_tag,
            commands::push_tag,
            commands::blame,
            commands_history::file_history,
            commands_history::compare_branches,
            commands_irebase::rebase_todo,
            commands_irebase::interactive_rebase,
            commands_partial::file_hunks,
            commands_partial::commit_partial,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
