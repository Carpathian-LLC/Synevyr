import { Channel, invoke } from "@tauri-apps/api/core";
import type { Resource, Setter, Signal } from "solid-js";
import { createStore, reconcile, unwrap } from "solid-js/store";

export type Wire = "openai" | "azure-openai" | "anthropic" | "gemini";

export interface Status {
  daemon: string;
  protocol: { major: number; minor: number };
  uptime_seconds: number;
  providers: number;
}

export interface Platform {
  id: string;
  label: string;
  wire: Wire;
  base_url: string;
  needs_key: boolean;
  local: boolean;
}

export interface Provider {
  name: string;
  catalog: string;
  wire: Wire;
  base_url: string;
  models: string[];
}

export interface Model {
  id: string;
  provider: string;
  no_tools: boolean;
}

export interface Models {
  models: Model[];
  unreachable: { provider: string; reason: string }[];
}

export const modelName = (model: Model) => `${model.provider}/${model.id}`;

export interface ChatMessage {
  role: "system" | "user" | "assistant";
  content: string;
  echo?: string;
}

export interface ChatSummary {
  id: string;
  title: string;
  model: string;
  playbook?: string;
  updated_at: number;
}

export interface SavedChat extends ChatSummary {
  messages: ChatMessage[];
}

export const chats = (workspace: number) => invoke<ChatSummary[]>("chats", { workspace });
export const chat = (id: string) => invoke<SavedChat>("chat", { id });
export const deleteChat = (id: string) => invoke<null>("delete_chat", { id });

export interface Answer {
  provider: string;
  model: string;
  text: string;
  no_tools: boolean;
  echo?: string;
}

export type Grade = "G0" | "G1" | "G2" | "G3";
export const GRADES: Grade[] = ["G0", "G1", "G2", "G3"];

export interface Tool {
  name: string;
  description: string;
  grade: Grade;
  floor: Grade;
  auto?: boolean;
  input_schema: unknown;
  integration?: string;
}

export type IntegrationKind = "stdio" | "http";
export type IntegrationStage = "connecting" | "listing";

export interface Integration {
  name: string;
  kind: IntegrationKind;
  display: string;
  tools: Tool[];
  last_error: string | null;
}

export interface Variable {
  name: string;
  value: string | null;
}

export type NewServer =
  | { kind: "stdio"; command: string; args: string[]; env: Variable[] }
  | { kind: "http"; url: string; key: string | null };

export interface NewIntegration {
  name: string;
  server: NewServer;
}

export type CallStatus =
  "pending" | "waiting" | "running" | "done" | "failed" | "declined" | "stopped";

export type CallGrant =
  | { kind: "playbook"; playbook: string }
  | { kind: "standing"; call: string }
  | { kind: "auto" }
  | { kind: "automatic" };

export interface ToolCall {
  id: string;
  tool: string;
  grade: Grade;
  arguments: unknown;
  status: CallStatus;
  result: string | null;
  grant?: CallGrant;
}

export interface NewProvider {
  catalog: string;
  name?: string;
  baseUrl?: string;
  apiKey?: string;
}

export interface Failure {
  code: number;
  message: string;
  field?: string;
}

export type StepKind = "model" | "approval" | "review";
export type RunStatus = "running" | "waiting" | "succeeded" | "failed" | "cancelled";
export type StepStatus = "pending" | "running" | "waiting" | "done" | "failed" | "skipped";

export interface StepSpec {
  name: string;
  kind: StepKind;
  model: string | null;
  instruction: string;
  playbook?: string | null;
}

export type PlayKind = "model" | "approval" | "review";

export interface PlaySpec {
  name: string;
  kind: PlayKind;
  instructions: string;
  automatic?: boolean;
}

export interface PlaybookSpec {
  name: string;
  description: string;
  category: string;
  instructions: string;
  skills: string[];
  tools: string[];
  preauthorized: string[];
  model: string | null;
  plays: PlaySpec[];
}

export interface SavePlaybook extends PlaybookSpec {
  replaces?: string;
  workspace?: number;
}

export interface PlaybookGate {
  level: string;
  level_name: string;
  granted: boolean;
}

export interface Playbook extends PlaybookSpec {
  updated_at: number;
  gate?: PlaybookGate;
  carpathian_level?: string;
  workspace: number | null;
  copied_from?: string;
  behind: boolean;
}

export interface Account {
  name: string;
  email: string;
}

export interface AccountStatus {
  signed_in: boolean;
  account?: Account;
}

export type ContentStatus =
  | { state: "not_downloaded" }
  | { state: "downloading" }
  | { state: "up_to_date"; playbooks: number; skills: number; checked_at: number }
  | { state: "failed"; problem: string };

export interface PairedBrowser {
  id: string;
  name: string;
  paired_at: number;
}

export interface Pairing {
  pairing_id: string;
  name: string;
  code?: string;
}

export interface RemoteConnect {
  on: boolean;
  organization?: string;
  online: boolean;
  removed?: boolean;
  models: boolean;
  peers: PairedBrowser[];
  pairings: Pairing[];
}

export type LevelStatus =
  "included" | "not_requested" | "pending" | "approved" | "denied" | "ended";

export interface Level {
  id: string;
  name: string;
  description: string;
  rank: number;
  open: boolean;
  categories: string[];
  status: LevelStatus;
  reason?: string;
}

export interface Access {
  signed_in: boolean;
  stale: boolean;
  levels: Level[];
  closes_at?: number;
}

export interface Application {
  level: string;
  organization: string;
  role: string;
  intended_use: string;
  scope: string;
  authorized_only: boolean;
  accepts_policy: boolean;
}

export const ACCEPTABLE_USE_POLICY = "https://carpathian.ai/legal/aup";
export const CARPATHIAN_SIGN_UP = "https://carpathian.ai/signup?service=synevyr";
export const MAX_APPLICATION_NAME_CHARS = 200;
export const MAX_APPLICATION_TEXT_CHARS = 4000;

export const MAX_PREAUTHORIZED_CALLS = 16;

export const playbookModel = (playbooks: Playbook[], name: string | null | undefined) =>
  playbooks.find((playbook) => playbook.name === name)?.model ?? null;

export interface SkillSpec {
  name: string;
  description: string;
  category: string;
  text: string;
}

export interface SaveSkill extends SkillSpec {
  replaces?: string;
}

export interface Skill extends SkillSpec {
  updated_at: number;
  carpathian_level?: string;
}

export type MemoryState = "suggested" | "kept";

export const MAX_MEMORY_CHARS = 500;

export interface Memory {
  id: number;
  workspace: number | null;
  text: string;
  state: MemoryState;
  updated_at: number;
}

export interface MemoryFilter {
  workspace?: number;
  platform?: boolean;
  state?: MemoryState;
}

export interface RunSummary {
  id: number;
  playbook: string;
  controller: string;
  status: RunStatus;
  steps_done: number;
  steps_total: number;
  error: string | null;
  started_at: number;
  finished_at: number | null;
  play?: string | null;
  workflow?: string;
}

export const runName = (run: RunSummary) => run.workflow ?? run.playbook;

export interface RunStep {
  name: string;
  kind: StepKind;
  requested_model: string | null;
  status: StepStatus;
  provider: string | null;
  model: string | null;
  output: string;
  error: string | null;
  started_at: number | null;
  finished_at: number | null;
  calls: ToolCall[];
  playbook?: string;
  goal_check?: GoalCheck;
  automatic?: boolean;
  run?: number;
  workflow_box?: number;
}

export type GoalVerdict = "met" | "not_met" | "unchecked";

export interface GoalCheck {
  verdict: GoalVerdict;
  reason: string;
}

export interface Run extends RunSummary {
  input: string;
  steps: RunStep[];
}

export const CANCELLED = 1002;
export const CARPATHIAN_UNREACHABLE = 1902;
export const MAX_TURNS = 64;
export const GOAL_TOOL = "run.goal_met";

export function failureOf(error: unknown): Failure {
  const failed =
    error instanceof Error && typeof error.cause === "object" && error.cause !== null
      ? error.cause
      : error;
  if (typeof failed === "object" && failed !== null && "message" in failed) {
    const { code, message, field } = failed as {
      code?: unknown;
      message?: unknown;
      field?: unknown;
    };
    const failure = { code: typeof code === "number" ? code : 0, message: String(message) };
    return typeof field === "string" ? { ...failure, field } : failure;
  }
  return { code: 0, message: String(failed) };
}

export function failureLine(lead: string, error: unknown): string {
  const failure = failureOf(error);
  return failure.code === CARPATHIAN_UNREACHABLE ? failure.message : `${lead} ${failure.message}`;
}

export function loaded<T>(resource: Resource<T>): T | undefined {
  return resource.error === undefined ? resource.latest : undefined;
}

export function refreshed(refetch: () => unknown): Promise<void> {
  return Promise.resolve(refetch()).then(
    () => undefined,
    () => undefined,
  );
}

function createReconciled<T>(key: string, initial: T | undefined): Signal<T | undefined> {
  const [store, setStore] = createStore<{ value: T | undefined }>({ value: initial });
  const set = (next: unknown) =>
    setStore("value", (previous) => {
      const value: unknown = typeof next === "function" ? next(unwrap(previous)) : next;
      return reconcile(value as T | undefined, { key })(previous);
    });
  const current = () => store.value;
  return [current, set as Setter<T | undefined>];
}

export function reconcileBy<T>(key: string): (initial: T | undefined) => Signal<T | undefined> {
  return (initial) => createReconciled(key, initial);
}

export const status = () => invoke<Status>("status");
export const runsItsOwnDaemon = () => invoke<boolean>("runs_its_own_daemon");
export const opensAtLogin = () => invoke<boolean>("opens_at_login");
export const setOpensAtLogin = (open: boolean) => invoke<null>("set_opens_at_login", { open });
export const quit = () => invoke<null>("quit");
export const SYNEVYR_PAGE = "https://carpathian.ai/synevyr";
export const openSynevyrPage = () => invoke<null>("open_synevyr_page");
export const openLogsFolder = () => invoke<null>("open_logs_folder");
export const accountStatus = () => invoke<AccountStatus>("account_status");
export const signIn = (request: string) => invoke<Account>("sign_in", { request });
export const signOut = () => invoke<null>("sign_out");
export const contentStatus = () => invoke<ContentStatus>("content_status");
export const checkContent = () => invoke<ContentStatus>("check_content");
export const access = () => invoke<Access>("access");
export const applyForLevel = (application: Application) =>
  invoke<Level>("apply_for_level", { application });
export const openAcceptableUsePolicy = () => invoke<null>("open_acceptable_use_policy");
export const openCarpathianSignUp = () => invoke<null>("open_carpathian_sign_up");
export const remoteConnect = () => invoke<RemoteConnect>("remote_connect");
export const turnOnRemoteConnect = (request: string) =>
  invoke<RemoteConnect>("turn_on_remote_connect", { request });
export const turnOffRemoteConnect = () => invoke<RemoteConnect>("turn_off_remote_connect");
export const decidePairing = (pairing: string, accept: boolean) =>
  invoke<RemoteConnect>("decide_pairing", { pairing, accept });
export const unpairBrowser = (peer: string) => invoke<RemoteConnect>("unpair_browser", { peer });
export const carpathianModels = (on: boolean) => invoke<RemoteConnect>("carpathian_models", { on });
export const catalog = () => invoke<Platform[]>("catalog");
export const providers = () => invoke<Provider[]>("providers");
export const models = () => invoke<Models>("models");
export const removeProvider = (name: string) => invoke<null>("remove_provider", { name });

export function addProvider(provider: NewProvider): Promise<Provider> {
  return invoke<Provider>("add_provider", {
    catalog: provider.catalog,
    name: provider.name ?? null,
    baseUrl: provider.baseUrl ?? null,
    apiKey: provider.apiKey ?? null,
  });
}

export interface Question {
  model: string;
  playbook: string;
  workspace: number;
  conversation: string;
  messages: ChatMessage[];
}

export function ask(
  request: string,
  asked: Question,
  onPiece: (piece: string) => void,
  onChange: (call: ToolCall) => void,
): Promise<Answer> {
  const onDelta = new Channel<string>();
  onDelta.onmessage = onPiece;
  const onCall = new Channel<ToolCall>();
  onCall.onmessage = onChange;
  const { model, playbook, workspace, conversation, messages } = asked;
  const question = {
    model,
    ...(playbook === "" ? {} : { playbook }),
    workspace,
    conversation,
    messages,
  };
  return invoke<Answer>("ask", { request, question, onDelta, onCall });
}

export const cancel = (request: string) => invoke<null>("cancel", { request }).catch(() => null);

export const tools = () => invoke<Tool[]>("tools");
export const gradeTool = (tool: string, grade: Grade) =>
  invoke<Tool>("grade_tool", { tool, grade });
export const autoTool = (tool: string, auto: boolean) => invoke<Tool>("auto_tool", { tool, auto });
export const decideCall = (call: string, approve: boolean, standing = false) =>
  invoke<ToolCall>("decide_call", { call, approve, standing });

export const playbooks = () => invoke<Playbook[]>("playbooks");
export const savePlaybook = (spec: SavePlaybook) => invoke<Playbook>("save_playbook", { spec });
export const removePlaybook = (name: string) => invoke<null>("remove_playbook", { name });
export const copyPlaybook = (name: string, workspace: number | null, copy: string) =>
  invoke<Playbook>("copy_playbook", { name, workspace, copy });
export const updatePlaybook = (name: string) => invoke<Playbook>("update_playbook", { name });
export const skills = () => invoke<Skill[]>("skills");
export const saveSkill = (spec: SaveSkill) => invoke<Skill>("save_skill", { spec });
export const removeSkill = (name: string) => invoke<null>("remove_skill", { name });
export const switchSkill = (name: string, workspace: number, on: boolean) =>
  invoke<null>("switch_skill", { name, workspace, on });
export const memories = (filter: MemoryFilter = {}) =>
  invoke<Memory[]>("memories", {
    workspace: filter.workspace ?? null,
    platform: filter.platform ?? null,
    state: filter.state ?? null,
  });
export const keepMemory = (id: number, text?: string) =>
  invoke<Memory>("keep_memory", { id, text: text ?? null });
export const writeMemory = (workspace: number | null, text: string) =>
  invoke<Memory>("write_memory", { workspace, text });
export const promoteMemory = (id: number) => invoke<Memory>("promote_memory", { id });
export const removeMemory = (id: number) => invoke<null>("remove_memory", { id });

export interface Workspace {
  id: number;
  name: string;
  description: string;
  folder: string;
  files: number;
  bytes: number;
  more: boolean;
  skills_off?: string[];
}

export interface WorkspaceFile {
  path: string;
  bytes: number;
  modified_at: number;
}

export interface WorkspaceFiles {
  files: WorkspaceFile[];
  folders: string[];
  truncated: boolean;
}

export interface WorkspacePath {
  path: string;
}

export interface WorkspaceText {
  path: string;
  bytes: number;
  text: string | null;
  truncated: boolean;
}

export const workspaces = () => invoke<Workspace[]>("workspaces");
export const createWorkspace = (name: string, description: string) =>
  invoke<Workspace>("create_workspace", { name, description });
export const renameWorkspace = (workspace: number, name: string) =>
  invoke<null>("rename_workspace", { workspace, name });
export const removeWorkspace = (workspace: number) =>
  invoke<null>("remove_workspace", { workspace });
export const workspaceFiles = (workspace: number) =>
  invoke<WorkspaceFiles>("workspace_files", { workspace });
export const readWorkspaceFile = (workspace: number, path: string) =>
  invoke<WorkspaceText>("read_workspace_file", { workspace, path });
export const saveWorkspaceFile = (workspace: number, path: string, text: string) =>
  invoke<WorkspacePath>("save_workspace_file", { workspace, path, text });
export const makeWorkspacePath = (workspace: number, path: string, folder: boolean) =>
  invoke<WorkspacePath>("make_workspace_path", { workspace, path, folder });
export const moveWorkspacePath = (workspace: number, path: string, to: string) =>
  invoke<WorkspacePath>("move_workspace_path", { workspace, path, to });
export const deleteWorkspaceFile = (workspace: number, path: string) =>
  invoke<null>("delete_workspace_file", { workspace, path });
export const clearWorkspace = (workspace: number) => invoke<null>("clear_workspace", { workspace });
export const openWorkspaceFolder = (workspace: number) =>
  invoke<null>("open_workspace_folder", { workspace });
export const integrations = () => invoke<Integration[]>("integrations");
export const removeIntegration = (name: string) => invoke<null>("remove_integration", { name });
export const pickProgram = () => invoke<string | null>("pick_program");

function stagesTo(onStage: (stage: IntegrationStage) => void): Channel<IntegrationStage> {
  const channel = new Channel<IntegrationStage>();
  channel.onmessage = onStage;
  return channel;
}

export function addIntegration(
  request: string,
  integration: NewIntegration,
  onStage: (stage: IntegrationStage) => void,
): Promise<Integration> {
  return invoke<Integration>("add_integration", {
    request,
    integration,
    onStage: stagesTo(onStage),
  });
}

export function refreshIntegration(
  request: string,
  name: string,
  onStage: (stage: IntegrationStage) => void,
): Promise<Integration> {
  return invoke<Integration>("refresh_integration", {
    request,
    name,
    onStage: stagesTo(onStage),
  });
}
export interface RunPlaybook {
  playbook: string;
  play?: string;
  input: string;
  max_turns?: number | null;
  workspace?: number | null;
  automatic?: string[];
}

export const runPlaybook = (run: RunPlaybook) => invoke<RunSummary>("run_playbook", { run });

export type BoxWork = { kind: "playbook"; playbook: string } | { kind: "wait" };

export type WorkflowBox = BoxWork & { id: number; x: number; y: number };

export type ArrowRule =
  | { kind: "always" }
  | { kind: "model_decides"; purpose: string }
  | { kind: "you_decide" }
  | { kind: "answer_mentions"; words: string }
  | { kind: "file_exists"; file: string }
  | { kind: "otherwise" };

export type RuleKind = ArrowRule["kind"];

export interface WorkflowArrow {
  from: number;
  to: number;
  rules: ArrowRule[];
}

export interface WorkflowSpec {
  name: string;
  description: string;
  boxes: WorkflowBox[];
  arrows: WorkflowArrow[];
}

export interface SaveWorkflow extends WorkflowSpec {
  workspace: number;
  replaces?: string;
}

export interface Workflow extends WorkflowSpec {
  workspace: number;
  updated_at: number;
}

export interface RunWorkflow {
  workspace: number;
  workflow: string;
  input: string;
  automatic?: boolean;
  max_turns?: number | null;
}

export const MAX_BOXES = 100;

export const workflows = (workspace: number) => invoke<Workflow[]>("workflows", { workspace });
export const saveWorkflow = (save: SaveWorkflow) => invoke<Workflow>("save_workflow", { save });
export const removeWorkflow = (workspace: number, name: string) =>
  invoke<null>("remove_workflow", { workspace, name });
export const runWorkflow = (run: RunWorkflow) => invoke<RunSummary>("run_workflow", { run });
export const runs = (playbook?: string, workspace?: number) =>
  invoke<RunSummary[]>("runs", { playbook: playbook ?? null, workspace: workspace ?? null });
export const run = (id: number) => invoke<Run>("run", { run: id });
export const approveRun = (id: number, approve: boolean, standing = false) =>
  invoke<RunSummary>("approve_run", { run: id, approve, standing });
export const cancelRun = (id: number) => invoke<RunSummary>("cancel_run", { run: id });
export const deleteRun = (id: number) => invoke<null>("delete_run", { run: id });
export const clearRuns = (workspace: number) => invoke<null>("clear_runs", { workspace });
export const steerRun = (request: string, id: number, instruction: string) =>
  invoke<RunSummary>("steer_run", { request, run: id, instruction, onQueued: new Channel<Run>() });

export function watchRun(request: string, id: number, onChange: (run: Run) => void): Promise<Run> {
  const channel = new Channel<Run>();
  channel.onmessage = onChange;
  return invoke<Run>("watch_run", { request, run: id, onChange: channel });
}

export interface PlayText {
  name: string;
  instructions: string;
}

export interface PlaybookText {
  description: string;
  instructions: string;
  skills: string[];
  plays?: PlayText[];
}

export interface PlaybookChange {
  description?: string;
  instructions?: string;
  skills?: string[];
  plays?: PlayText[];
}

export interface Suggestion {
  id: number;
  playbook: string;
  run?: number;
  reason: string;
  was: PlaybookText;
  change: PlaybookChange;
  created_at: number;
}

export const suggestPlaybook = (request: string, playbook: string, run: number | null) =>
  invoke<Suggestion>("suggest_playbook", { request, playbook, run });
export const suggestions = (playbook: string) => invoke<Suggestion[]>("suggestions", { playbook });
export const keepSuggestion = (id: number) => invoke<Playbook>("keep_suggestion", { id });
export const discardSuggestion = (id: number) => invoke<null>("discard_suggestion", { id });
