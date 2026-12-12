//! The commands the console window calls, one per thing it shows or changes. Each hands the
//! work to [`Backend`], which reaches the daemon over the same protocol as every client.

pub mod accounts;
pub mod chats;
pub mod improvements;
pub mod integrations;
pub mod library;
pub mod logs;
pub mod runs;
pub mod workflows;
pub mod workspaces;
#[macro_use]
mod registry;
#[cfg(test)]
mod tests;

use synevyr_protocol::methods::{
    AddProviderParams, CatalogEntry, CompleteParams, CompleteResult, DecideCallParams, Grade,
    KeepMemoryParams, ListMemoriesParams, MemoryInfo, MemoryState, ModelsResult, PlaybookInfo,
    ProviderInfo, SavePlaybookParams, SaveSkillParams, SkillInfo, StatusResult, ToolCallInfo,
    ToolInfo, WriteMemoryParams,
};
use tauri::ipc::Channel;
use tauri::{AppHandle, Runtime, State};

use crate::backend::Backend;
use crate::error::{BrowserError, CommandError};
use crate::login::{self, Launcher, LoginItem};
use crate::navigation::Browser;

#[tauri::command]
pub async fn status(backend: State<'_, Backend>) -> Result<StatusResult, CommandError> {
    backend.status().await
}

/// Whether the daemon runs inside this app, and so stops when the app quits.
#[tauri::command]
#[expect(clippy::needless_pass_by_value, reason = "Tauri hands command arguments over owned")]
pub fn runs_its_own_daemon(backend: State<'_, Backend>) -> bool {
    backend.runs_its_own_daemon()
}

/// Whether Synevyr opens in the background when the user logs in. Without a launcher it fails
/// with why, and Settings shows that under the switch, which stays off and disabled.
#[tauri::command]
#[expect(clippy::needless_pass_by_value, reason = "Tauri hands command arguments over owned")]
pub fn opens_at_login(launcher: State<'_, Launcher>) -> Result<bool, CommandError> {
    Ok(launcher.available()?.is_on()?)
}

/// Turns opening at login on or off.
#[tauri::command]
#[expect(clippy::needless_pass_by_value, reason = "Tauri hands command arguments over owned")]
pub fn set_opens_at_login(launcher: State<'_, Launcher>, open: bool) -> Result<(), CommandError> {
    let launcher = launcher.available()?;
    if open {
        login::turn_on(launcher)?;
    } else {
        launcher.disable()?;
    }
    Ok(())
}

/// Quits the app, which stops the daemon too when the app runs its own.
#[tauri::command]
#[expect(clippy::needless_pass_by_value, reason = "Tauri hands command arguments over owned")]
pub fn quit<R: Runtime>(app: AppHandle<R>) {
    app.exit(0);
}

/// Synevyr's page on Carpathian's site, which the sidebar's footer links to.
const SYNEVYR_PAGE: &str = "https://carpathian.ai/synevyr";

/// Opens Synevyr's page in the user's default browser, never in the app's window. The window
/// can't name the address, so it can't have this command open any other.
#[tauri::command]
pub async fn open_synevyr_page<R: Runtime>(
    app: AppHandle<R>,
    browser: State<'_, Browser<R>>,
) -> Result<(), CommandError> {
    open_page(app, &browser, SYNEVYR_PAGE).await
}

/// Opens `address`, one of the pages the app names itself, in the user's browser, off the main
/// thread.
async fn open_page<R: Runtime>(
    app: AppHandle<R>,
    browser: &Browser<R>,
    address: &'static str,
) -> Result<(), CommandError> {
    let open = browser.0;
    let opened = off_the_main_thread(move || open(&app, address)).await;
    Ok(opened.map_err(|source| BrowserError { address, source })?)
}

/// Runs `open`, an opener plugin call, on one of Tauri's blocking threads. The call waits on
/// the system (on macOS until `/usr/bin/open` returns, on Linux for each launcher it tries), and
/// a synchronous command runs on the main thread, so the window keeps responding meanwhile.
async fn off_the_main_thread(
    open: impl FnOnce() -> Result<(), tauri_plugin_opener::Error> + Send + 'static,
) -> Result<(), tauri_plugin_opener::Error> {
    let joined = tauri::async_runtime::spawn_blocking(open).await;
    joined.map_err(tauri_plugin_opener::Error::from).and_then(|opened| opened)
}

#[tauri::command]
pub async fn catalog(backend: State<'_, Backend>) -> Result<Vec<CatalogEntry>, CommandError> {
    backend.catalog().await
}

#[tauri::command]
pub async fn providers(backend: State<'_, Backend>) -> Result<Vec<ProviderInfo>, CommandError> {
    backend.providers().await
}

#[tauri::command]
pub async fn add_provider(
    backend: State<'_, Backend>,
    catalog: String,
    name: Option<String>,
    base_url: Option<String>,
    api_key: Option<String>,
) -> Result<ProviderInfo, CommandError> {
    backend.add_provider(&AddProviderParams { catalog, name, base_url, api_key }).await
}

#[tauri::command]
pub async fn remove_provider(
    backend: State<'_, Backend>,
    name: String,
) -> Result<(), CommandError> {
    backend.remove_provider(&name).await
}

#[tauri::command]
pub async fn models(backend: State<'_, Backend>) -> Result<ModelsResult, CommandError> {
    backend.models().await
}

/// Answers `question`, the chat so far, taking on the playbook it names, if any. The text
/// streams to `on_delta` and each tool call change to `on_call`; the window decides a waiting
/// call with [`decide_call`].
#[tauri::command]
pub async fn ask(
    backend: State<'_, Backend>,
    request: String,
    question: CompleteParams,
    on_delta: Channel<String>,
    on_call: Channel<ToolCallInfo>,
) -> Result<CompleteResult, CommandError> {
    // A window that closed mid-answer can't receive the rest; the answer still ends.
    let on_piece = |piece: &str| drop(on_delta.send(piece.to_owned()));
    let on_change = |call: &ToolCallInfo| drop(on_call.send(call.clone()));
    backend.ask(request, &question, on_piece, on_change).await
}

/// Every tool a model can call, with its grade and floor, for the Toolkit.
#[tauri::command]
pub async fn tools(backend: State<'_, Backend>) -> Result<Vec<ToolInfo>, CommandError> {
    backend.tools().await
}

/// Sets the grade `tool` runs at, from its floor up to G3.
#[tauri::command]
pub async fn grade_tool(
    backend: State<'_, Backend>,
    tool: String,
    grade: Grade,
) -> Result<ToolInfo, CommandError> {
    backend.grade_tool(&tool, grade).await
}

/// Puts `tool` on Auto, so its calls run without asking at any grade, or takes it off.
#[tauri::command]
pub async fn auto_tool(
    backend: State<'_, Backend>,
    tool: String,
    auto: bool,
) -> Result<ToolInfo, CommandError> {
    backend.auto_tool(&tool, auto).await
}

/// Runs or declines a tool call waiting in a chat or a run. `standing`, which the window may
/// leave out, also lets the later G2 calls of the same tool in that chat or run go without
/// asking.
#[tauri::command]
pub async fn decide_call(
    backend: State<'_, Backend>,
    call: String,
    approve: bool,
    standing: Option<bool>,
) -> Result<ToolCallInfo, CommandError> {
    let standing = standing.unwrap_or_default();
    backend.decide_call(&DecideCallParams { call, approve, standing }).await
}

/// Every playbook, for the Playbooks screen, the picker in Chat and the Plays editor.
#[tauri::command]
pub async fn playbooks(backend: State<'_, Backend>) -> Result<Vec<PlaybookInfo>, CommandError> {
    backend.playbooks().await
}

/// Saves the playbook the editor holds. The console sends it as `spec`, with `replaces` naming
/// the saved playbook it edits, so an edit or a rename never saves a second playbook, and
/// `workspace` naming the workspace a new one goes in.
#[tauri::command]
pub async fn save_playbook(
    backend: State<'_, Backend>,
    spec: SavePlaybookParams,
) -> Result<PlaybookInfo, CommandError> {
    backend.save_playbook(&spec).await
}

/// Deletes a playbook. A playbook a workflow's box runs stays, and the error names the
/// workflows.
#[tauri::command]
pub async fn remove_playbook(
    backend: State<'_, Backend>,
    name: String,
) -> Result<(), CommandError> {
    backend.remove_playbook(&name).await
}

/// Every skill, for the Skills screen and the skill picker in the playbook editor.
#[tauri::command]
pub async fn skills(backend: State<'_, Backend>) -> Result<Vec<SkillInfo>, CommandError> {
    backend.skills().await
}

/// Saves the skill the editor holds, sent as `spec` with `replaces` naming the saved skill it
/// edits. A rename carries over to every playbook that includes the skill.
#[tauri::command]
pub async fn save_skill(
    backend: State<'_, Backend>,
    spec: SaveSkillParams,
) -> Result<SkillInfo, CommandError> {
    backend.save_skill(&spec).await
}

/// Deletes a skill. A skill a playbook includes stays, and the error names the playbooks.
#[tauri::command]
pub async fn remove_skill(backend: State<'_, Backend>, name: String) -> Result<(), CommandError> {
    backend.remove_skill(&name).await
}

/// The workspace memories of `workspace`, the platform memories when `platform` is true, or
/// both, suggested, kept or both, newest first. Each filter left out lists more.
#[tauri::command]
pub async fn memories(
    backend: State<'_, Backend>,
    workspace: Option<u64>,
    platform: Option<bool>,
    state: Option<MemoryState>,
) -> Result<Vec<MemoryInfo>, CommandError> {
    let platform = platform.unwrap_or_default();
    backend.memories(&ListMemoriesParams { workspace, platform, state }).await
}

/// Keeps memory `id`, as written or with `text` in its place. Keeping a kept memory with new
/// text edits it.
#[tauri::command]
pub async fn keep_memory(
    backend: State<'_, Backend>,
    id: u64,
    text: Option<String>,
) -> Result<MemoryInfo, CommandError> {
    backend.keep_memory(&KeepMemoryParams { id, text }).await
}

/// Saves `text` as a kept workspace memory of `workspace`, or a platform memory when it's left
/// out.
#[tauri::command]
pub async fn write_memory(
    backend: State<'_, Backend>,
    workspace: Option<u64>,
    text: String,
) -> Result<MemoryInfo, CommandError> {
    backend.write_memory(&WriteMemoryParams { workspace, text }).await
}

/// Makes memory `id` a platform memory, which answers in every workspace read.
#[tauri::command]
pub async fn promote_memory(
    backend: State<'_, Backend>,
    id: u64,
) -> Result<MemoryInfo, CommandError> {
    backend.promote_memory(id).await
}

/// Discards a suggested memory or forgets a kept one.
#[tauri::command]
pub async fn remove_memory(backend: State<'_, Backend>, id: u64) -> Result<(), CommandError> {
    backend.remove_memory(id).await
}

/// Stops the answer, watch, instruction or integration stream the window started as
/// `request`.
#[tauri::command]
#[expect(clippy::needless_pass_by_value, reason = "Tauri hands command arguments over owned")]
pub fn cancel(backend: State<'_, Backend>, request: String) {
    backend.cancel(&request);
}

commands![
    status,
    runs_its_own_daemon,
    opens_at_login,
    set_opens_at_login,
    quit,
    open_synevyr_page,
    logs::open_logs_folder,
    catalog,
    providers,
    add_provider,
    remove_provider,
    models,
    ask,
    tools,
    grade_tool,
    auto_tool,
    decide_call,
    playbooks,
    save_playbook,
    remove_playbook,
    library::copy_playbook,
    library::update_playbook,
    skills,
    save_skill,
    remove_skill,
    memories,
    keep_memory,
    write_memory,
    promote_memory,
    remove_memory,
    integrations::integrations,
    integrations::add_integration,
    integrations::refresh_integration,
    integrations::remove_integration,
    integrations::pick_program,
    runs::run_playbook,
    runs::runs,
    runs::run,
    runs::watch_run,
    runs::approve_run,
    runs::steer_run,
    runs::cancel_run,
    runs::delete_run,
    runs::clear_runs,
    workspaces::create_workspace,
    workspaces::workspaces,
    workspaces::rename_workspace,
    workspaces::remove_workspace,
    workspaces::switch_skill,
    workspaces::workspace_files,
    workspaces::read_workspace_file,
    workspaces::save_workspace_file,
    workspaces::make_workspace_path,
    workspaces::move_workspace_path,
    workspaces::delete_workspace_file,
    workspaces::clear_workspace,
    workspaces::open_workspace_folder,
    chats::chats,
    chats::chat,
    chats::delete_chat,
    workflows::workflows,
    workflows::save_workflow,
    workflows::remove_workflow,
    workflows::run_workflow,
    improvements::suggest_playbook,
    improvements::suggestions,
    improvements::keep_suggestion,
    improvements::discard_suggestion,
    accounts::account_status,
    accounts::sign_in,
    accounts::sign_out,
    accounts::access,
    accounts::apply_for_level,
    accounts::content_status,
    accounts::check_content,
    accounts::open_acceptable_use_policy,
    accounts::open_carpathian_sign_up,
    accounts::remote_connect,
    accounts::turn_on_remote_connect,
    accounts::turn_off_remote_connect,
    accounts::decide_pairing,
    accounts::unpair_browser,
    accounts::carpathian_models,
    cancel,
];
