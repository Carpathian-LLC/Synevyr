import {
  Show,
  createEffect,
  createMemo,
  createResource,
  createSignal,
  on,
  untrack,
} from "solid-js";
import { createStore } from "solid-js/store";

import * as api from "../api";
import { ArrowRules } from "../components/ArrowRules";
import { Button } from "../components/Button";
import { Card } from "../components/Card";
import { DeleteCard } from "../components/DeleteCard";
import { TextField } from "../components/Field";
import { Launcher } from "../components/Launcher";
import { Notice } from "../components/Notice";
import { Opened } from "../components/Opened";
import { Page } from "../components/Page";
import { WorkflowCanvas } from "../components/WorkflowCanvas";
import { createFormFailure } from "../failure";
import { useNav } from "../nav";
import { type Chosen, type WorkflowDraft, arrowAt, ruleFields, withoutArrow } from "../workflow";
import { useWorkspaces } from "../workspace";

const FIELDS = ["/name", "/description"];
const NONSTOP = "Every box runs automatically. You Decide takes the first arrow that matches.";

export interface WorkflowEditorProps {
  name: string | null;
}

export function WorkflowEditor(props: WorkflowEditorProps) {
  const go = useNav();
  const choice = useWorkspaces();
  const workspace = createMemo(() => choice?.current()?.id);
  createEffect(on(workspace, () => go({ to: "workflows" }), { defer: true }));
  return (
    <Show when={workspace()} keyed>
      {(id) => (
        <Opened
          name={props.name}
          kind="Workflow"
          back={{ to: "workflows" }}
          list={() => api.workflows(id)}
        >
          {(original) => <Editor workspace={id} original={original} />}
        </Opened>
      )}
    </Show>
  );
}

const copied = (workflow: api.Workflow | undefined): WorkflowDraft => ({
  boxes: workflow?.boxes.map((box) => ({ ...box })) ?? [],
  arrows:
    workflow?.arrows.map((arrow) => ({
      ...arrow,
      rules: arrow.rules.map((rule) => ({ ...rule })),
    })) ?? [],
});

interface EditorProps {
  workspace: number;
  original: api.Workflow | undefined;
}

function Editor(props: EditorProps) {
  const go = useNav();
  const [playbooks] = createResource(api.playbooks);
  const original = untrack(() => props.original);
  const workspace = untrack(() => props.workspace);
  const [name, setName] = createSignal(original?.name ?? "");
  const [description, setDescription] = createSignal(original?.description ?? "");
  const [draft, setDraft] = createStore<WorkflowDraft>(copied(original));
  const [chosen, setChosen] = createSignal<Chosen>();
  const [launching, setLaunching] = createSignal(false);
  const [busy, setBusy] = createSignal(false);
  const chosenArrow = () => {
    const now = chosen();
    return now && "arrow" in now && draft.arrows[now.arrow] ? now.arrow : undefined;
  };
  const failure = createFormFailure(() => {
    const at = chosenArrow();
    return [...FIELDS, ...(at === undefined ? [] : ruleFields(at, draft.arrows[at]?.rules ?? []))];
  });

  const typed = (field: string, set: (value: string) => void) => (value: string) => {
    set(value);
    failure.clearAt(field);
  };
  const removeArrow = (at: number) => {
    failure.clearInside("/arrows");
    setDraft((now) => withoutArrow(now, at));
    setChosen();
    document.querySelector<HTMLElement>("main h1")?.focus();
  };

  const save = async () => {
    if (busy()) return;
    setBusy(true);
    try {
      await api.saveWorkflow({
        workspace,
        name: name(),
        description: description(),
        boxes: draft.boxes.map((box) => ({ ...box })),
        arrows: draft.arrows.map((arrow) => ({ ...arrow, rules: [...arrow.rules] })),
        ...(original ? { replaces: original.name } : {}),
      });
      go({ to: "workflows" });
    } catch (error) {
      failure.fail(error);
      const at = arrowAt(api.failureOf(error).field);
      if (at !== undefined) setChosen({ arrow: at });
      setBusy(false);
    }
  };

  const remove = async () => {
    if (!original) return;
    try {
      await api.removeWorkflow(workspace, original.name);
      go({ to: "workflows" });
    } catch (error) {
      failure.fail(error);
    }
  };

  return (
    <Page
      title={original ? original.name : "New Workflow"}
      lead="Drag playbooks in and join them with arrows."
      actions={
        <>
          <Button icon="back" onClick={() => go({ to: "workflows" })}>
            Back
          </Button>
          <Show when={original}>
            <Button icon="play" onClick={() => setLaunching(true)}>
              Run Workflow
            </Button>
          </Show>
          <Button kind="primary" onClick={() => void save()}>
            Save
          </Button>
        </>
      }
    >
      <Show when={failure.banner()}>{(message) => <Notice kind="error">{message()}</Notice>}</Show>
      <Show when={original && launching()}>
        <Launcher
          title={`Run ${original?.name ?? ""}`}
          detail="The first box works on what you give it here."
          nonstop={NONSTOP}
          start={(input, maxTurns, _workspace, automatic) =>
            api.runWorkflow({
              workspace,
              workflow: original?.name ?? "",
              input,
              max_turns: maxTurns,
              ...(automatic.all ? { automatic: true } : {}),
            })
          }
          onClose={() => setLaunching(false)}
        />
      </Show>
      <Card>
        <div class="form-pair">
          <TextField
            label="Name"
            value={name()}
            onInput={typed("/name", setName)}
            error={failure.errorAt("/name")}
          />
          <TextField
            label="What it's for (optional)"
            value={description()}
            onInput={typed("/description", setDescription)}
            error={failure.errorAt("/description")}
          />
        </div>
      </Card>
      <WorkflowCanvas
        draft={draft}
        setDraft={setDraft}
        playbooks={api.loaded(playbooks) ?? []}
        chosen={chosen()}
        onChoose={setChosen}
      />
      <Show when={chosenArrow() !== undefined}>
        <ArrowRules
          draft={draft}
          setDraft={setDraft}
          at={chosenArrow() ?? 0}
          failure={failure}
          onRemove={() => removeArrow(chosenArrow() ?? 0)}
        />
      </Show>
      <Show when={original}>
        <DeleteCard thing="Workflow" detail="Its runs stay on the Runs page." onDelete={remove} />
      </Show>
    </Page>
  );
}
