//! IPC for the user's own listening data.

use tauri::State;

use crate::error::Result;
use crate::history::Play;
use crate::AppState;

#[tauri::command]
pub fn history_record(state: State<AppState>, play: Play) -> Result<()> {
    state.history.record(&state.library, &play)
}

#[tauri::command]
pub fn history_clear(state: State<AppState>, from: Option<i64>, to: Option<i64>) -> Result<()> {
    state.library.clear_history(from, to)
}

#[tauri::command]
pub fn history_private_get(state: State<AppState>) -> bool {
    state.history.is_private()
}

#[tauri::command]
pub fn history_private_set(state: State<AppState>, on: bool) {
    state.history.set_private(on);
}
