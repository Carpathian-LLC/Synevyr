import { For, Show, createResource, createSignal, untrack } from "solid-js";

import * as api from "../api";
import { Button } from "../components/Button";
import { Card, Row, RowList } from "../components/Card";
import { SelectField } from "../components/Field";
import { Notice } from "../components/Notice";
import { createFormFailure } from "../failure";
import { passFocus } from "../focus";

const EVENTS: { value: api.HookEvent; label: string }[] = [
  { value: "finished", label: "Finishes" },
  { value: "failed", label: "Fails" },
  { value: "waiting", label: "Waits on you" },
];
const ACTIONS: { value: api.HookAction; label: string }[] = [
  { value: "notify", label: "Notify me" },
  { value: "run", label: "Start a workflow" },
];
const WHEN: Record<api.HookEvent, string> = {
  finished: "finishes",
  failed: "fails",
  waiting: "waits on you",
};
const PICK = { value: "", label: "Pick a workflow" };
const STARTS = "/starts";
const NOTIFY_HINT =
  "A system notification says which run it was. It shows while the Synevyr app is open, in its window or in the menu bar or tray; with the app quit, no one sees it.";
const RUN_HINT = `It starts on this run's final output. Its G2 and G3 calls still wait for you unless a playbook pre-authorizes them, and a chain of runs started by hooks stops after ${String(api.MAX_HOOK_DEPTH)}.`;

type Draft = "new" | number;

const chosen = <K extends string>(choices: { value: K }[], value: string, fallback: K): K =>
  choices.find((choice) => choice.value === value)?.value ?? fallback;

function hookLine(hook: api.HookSpec): string {
  const then = hook.action === "notify" ? "notify you" : `start ${hook.starts ?? ""}`;
  return `When a run ${WHEN[hook.event]}, ${then}`;
}

export interface HooksProps {
  workflow: string;
}

export function Hooks(props: HooksProps) {
  const [hooks, { refetch }] = createResource(() => props.workflow, api.hooks, {
    storage: api.reconcileBy<api.Hook[]>("id"),
  });
  const [workflows] = createResource(api.workflows);
  const [draft, setDraft] = createSignal<Draft>();
  const [problem, setProblem] = createSignal<string>();

  const names = () => (api.loaded(workflows) ?? []).map((workflow) => workflow.name);
  const closed = () => {
    setDraft();
    void refetch();
  };
  const acting = new Set<number>();
  const remove = async (id: number) => {
    if (acting.has(id)) return;
    acting.add(id);
    const pass = passFocus();
    setProblem();
    try {
      await api.removeHook(id);
    } catch (error) {
      setProblem(`Couldn't remove the hook. ${api.failureOf(error).message}`);
    }
    await api.refreshed(refetch);
    acting.delete(id);
    pass();
  };
  const open = (next: Draft) => {
    setProblem();
    setDraft(next);
  };

  return (
    <Card
      title="Hooks"
      detail="What happens when a run of this workflow finishes, fails or waits on you: a notification, or another workflow started on the run's final output."
      actions={
        <Button icon="plus" onClick={() => open("new")}>
          Add a Hook
        </Button>
      }
    >
      <Show when={problem()}>{(message) => <Notice kind="error">{message()}</Notice>}</Show>
      <Show when={hooks.error}>
        {(error) => (
          <Notice kind="error">Couldn't load the hooks. {api.failureOf(error()).message}</Notice>
        )}
      </Show>
      <RowList>
        <Show when={draft() === "new"}>
          <Row>
            <HookForm workflow={props.workflow} hook={undefined} names={names()} onClose={closed} />
          </Row>
        </Show>
        <For each={api.loaded(hooks) ?? []}>
          {(hook) => (
            <Show
              when={draft() === hook.id}
              fallback={
                <Row
                  title={hookLine(hook)}
                  trail={
                    <>
                      <Button onClick={() => open(hook.id)}>Edit</Button>
                      <Button onClick={() => void remove(hook.id)}>Remove</Button>
                    </>
                  }
                />
              }
            >
              <Row>
                <HookForm workflow={props.workflow} hook={hook} names={names()} onClose={closed} />
              </Row>
            </Show>
          )}
        </For>
        <Show when={api.loaded(hooks)?.length === 0 && draft() !== "new"}>
          <Row detail="No hooks yet. Add one to hear when a run ends or needs you, or to start the next workflow." />
        </Show>
      </RowList>
    </Card>
  );
}

interface HookFormProps {
  workflow: string;
  hook: api.Hook | undefined;
  names: string[];
  onClose: () => void;
}

function HookForm(props: HookFormProps) {
  const saved = untrack(() => props.hook);
  const [event, setEvent] = createSignal<api.HookEvent>(saved?.event ?? "finished");
  const [action, setAction] = createSignal<api.HookAction>(saved?.action ?? "notify");
  const [starts, setStarts] = createSignal(saved?.starts ?? PICK.value);
  const [busy, setBusy] = createSignal(false);
  const failure = createFormFailure(() => (action() === "run" ? [STARTS] : []));

  const choices = () => [
    PICK,
    ...[...new Set([...props.names, starts()])]
      .filter((name) => name !== PICK.value)
      .map((name) => ({ value: name, label: name })),
  ];
  const save = async () => {
    if (busy()) return;
    setBusy(true);
    const hook: api.HookSpec = { workflow: props.workflow, event: event(), action: action() };
    if (action() === "run") hook.starts = starts();
    try {
      await api.saveHook(hook, saved?.id ?? null);
      props.onClose();
    } catch (error) {
      failure.fail(error);
      setBusy(false);
    }
  };

  return (
    <div class="form">
      <div class="form-pair">
        <SelectField
          label="When a run"
          value={event()}
          choices={EVENTS}
          onChange={(value) => setEvent(chosen(EVENTS, value, "finished"))}
        />
        <SelectField
          label="Then"
          value={action()}
          choices={ACTIONS}
          hint={action() === "notify" ? NOTIFY_HINT : undefined}
          onChange={(value) => {
            setAction(chosen(ACTIONS, value, "notify"));
            failure.clearAt(STARTS);
          }}
        />
      </div>
      <Show when={action() === "run"}>
        <SelectField
          label="Workflow to start"
          value={starts()}
          choices={choices()}
          hint={RUN_HINT}
          error={failure.errorAt(STARTS)}
          onChange={(value) => {
            setStarts(value);
            failure.clearAt(STARTS);
          }}
        />
      </Show>
      <Show when={failure.banner()}>
        {(message) => <Notice kind="error">{`Couldn't save the hook. ${message()}`}</Notice>}
      </Show>
      <div class="row">
        <Button kind="primary" disabled={busy()} onClick={() => void save()}>
          Save Hook
        </Button>
        <Button onClick={() => props.onClose()}>Cancel</Button>
      </div>
    </div>
  );
}
