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

export type CallGrant = { kind: "playbook"; playbook: string } | { kind: "standing"; call: string };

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

export type StepKind = "model" | "approval";
export type RunStatus = "running" | "waiting" | "succeeded" | "failed" | "cancelled";
export type StepStatus = "pending" | "running" | "waiting" | "done" | "failed" | "skipped";

export interface StepSpec {
  name: string;
  kind: StepKind;
  model: string | null;
  instruction: string;
  playbook?: string | null;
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
}

export interface SavePlaybook extends PlaybookSpec {
  replaces?: string;
}

export interface Playbook extends PlaybookSpec {
  updated_at: number;
}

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
}

export type MemoryState = "suggested" | "kept";

export const MAX_MEMORY_CHARS = 500;

export interface Memory {
  id: number;
  playbook: string;
  text: string;
  state: MemoryState;
  updated_at: number;
}

export interface MemoryFilter {
  playbook?: string;
  state?: MemoryState;
}

export interface WorkflowSpec {
  name: string;
  description: string;
  steps: StepSpec[];
}

export interface SaveWorkflow extends WorkflowSpec {
  replaces?: string;
}

export interface RunSummary {
  id: number;
  workflow: string;
  controller: string;
  status: RunStatus;
  steps_done: number;
  steps_total: number;
  error: string | null;
  started_at: number;
  finished_at: number | null;
}

export interface Workflow extends WorkflowSpec {
  updated_at: number;
  last_run: RunSummary | null;
}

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
}

export interface Run extends RunSummary {
  input: string;
  steps: RunStep[];
}

export const CANCELLED = 1002;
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
  const { model, playbook, messages } = asked;
  const question = { model, ...(playbook === "" ? {} : { playbook }), messages };
  return invoke<Answer>("ask", { request, question, onDelta, onCall });
}

export const cancel = (request: string) => invoke<null>("cancel", { request }).catch(() => null);

export const tools = () => invoke<Tool[]>("tools");
export const gradeTool = (tool: string, grade: Grade) =>
  invoke<Tool>("grade_tool", { tool, grade });
export const decideCall = (call: string, approve: boolean) =>
  invoke<ToolCall>("decide_call", { call, approve });

export const workflows = () => invoke<Workflow[]>("workflows");
export const saveWorkflow = (spec: SaveWorkflow) => invoke<Workflow>("save_workflow", { spec });
export const removeWorkflow = (name: string) => invoke<null>("remove_workflow", { name });
export const playbooks = () => invoke<Playbook[]>("playbooks");
export const savePlaybook = (spec: SavePlaybook) => invoke<Playbook>("save_playbook", { spec });
export const removePlaybook = (name: string) => invoke<null>("remove_playbook", { name });
export const skills = () => invoke<Skill[]>("skills");
export const saveSkill = (spec: SaveSkill) => invoke<Skill>("save_skill", { spec });
export const removeSkill = (name: string) => invoke<null>("remove_skill", { name });
export const memories = (filter: MemoryFilter = {}) =>
  invoke<Memory[]>("memories", { playbook: filter.playbook ?? null, state: filter.state ?? null });
export const keepMemory = (id: number, text?: string) =>
  invoke<Memory>("keep_memory", { id, text: text ?? null });
export const writeMemory = (playbook: string, text: string) =>
  invoke<Memory>("write_memory", { playbook, text });
export const removeMemory = (id: number) => invoke<null>("remove_memory", { id });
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
export const runWorkflow = (workflow: string, input: string, maxTurns: number | null = null) =>
  invoke<RunSummary>("run_workflow", { workflow, input, maxTurns });
export const runs = (workflow?: string) =>
  invoke<RunSummary[]>("runs", { workflow: workflow ?? null });
export const run = (id: number) => invoke<Run>("run", { run: id });
export const approveRun = (id: number, approve: boolean, standing = false) =>
  invoke<RunSummary>("approve_run", { run: id, approve, standing });
export const cancelRun = (id: number) => invoke<RunSummary>("cancel_run", { run: id });
export const steerRun = (request: string, id: number, instruction: string) =>
  invoke<RunSummary>("steer_run", { request, run: id, instruction, onQueued: new Channel<Run>() });

export function watchRun(request: string, id: number, onChange: (run: Run) => void): Promise<Run> {
  const channel = new Channel<Run>();
  channel.onmessage = onChange;
  return invoke<Run>("watch_run", { request, run: id, onChange: channel });
}
