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
}

export interface Models {
  models: Model[];
  unreachable: { provider: string; reason: string }[];
}

export interface ChatMessage {
  role: "system" | "user" | "assistant";
  content: string;
}

export interface Answer {
  provider: string;
  model: string;
  text: string;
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
}

export type StepKind = "model" | "approval";
export type RunStatus = "running" | "waiting" | "succeeded" | "failed" | "cancelled";
export type StepStatus = "pending" | "running" | "waiting" | "done" | "failed" | "skipped";

export interface StepSpec {
  name: string;
  kind: StepKind;
  model: string | null;
  instruction: string;
}

export interface WorkflowSpec {
  name: string;
  description: string;
  steps: StepSpec[];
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
}

export interface Run extends RunSummary {
  input: string;
  steps: RunStep[];
}

export const CANCELLED = 1002;

export function failureOf(error: unknown): Failure {
  const failed =
    error instanceof Error && typeof error.cause === "object" && error.cause !== null
      ? error.cause
      : error;
  if (typeof failed === "object" && failed !== null && "message" in failed) {
    const { code, message } = failed as { code?: unknown; message?: unknown };
    return { code: typeof code === "number" ? code : 0, message: String(message) };
  }
  return { code: 0, message: String(failed) };
}

export function loaded<T>(resource: Resource<T>): T | undefined {
  return resource.error === undefined ? resource.latest : undefined;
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

export function ask(
  request: string,
  model: string | undefined,
  messages: ChatMessage[],
  onPiece: (piece: string) => void,
): Promise<Answer> {
  const onDelta = new Channel<string>();
  onDelta.onmessage = onPiece;
  return invoke<Answer>("ask", { request, model: model ?? null, messages, onDelta });
}

export const cancel = (request: string) => invoke<null>("cancel", { request });

export const workflows = () => invoke<Workflow[]>("workflows");
export const saveWorkflow = (spec: WorkflowSpec) => invoke<Workflow>("save_workflow", { spec });
export const removeWorkflow = (name: string) => invoke<null>("remove_workflow", { name });
export const runWorkflow = (workflow: string, input: string) =>
  invoke<RunSummary>("run_workflow", { workflow, input });
export const runs = (workflow?: string) =>
  invoke<RunSummary[]>("runs", { workflow: workflow ?? null });
export const run = (id: number) => invoke<Run>("run", { run: id });
export const approveRun = (id: number, approve: boolean) =>
  invoke<RunSummary>("approve_run", { run: id, approve });
export const cancelRun = (id: number) => invoke<RunSummary>("cancel_run", { run: id });

export function watchRun(request: string, id: number, onChange: (run: Run) => void): Promise<Run> {
  const channel = new Channel<Run>();
  channel.onmessage = onChange;
  return invoke<Run>("watch_run", { request, run: id, onChange: channel });
}
