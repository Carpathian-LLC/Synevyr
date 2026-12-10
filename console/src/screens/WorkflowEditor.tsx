import type { JSX } from "solid-js";
import { For, Show, createResource, createSignal, untrack } from "solid-js";
import { createStore } from "solid-js/store";

import * as api from "../api";
import { Button } from "../components/Button";
import { Card } from "../components/Card";
import { DeleteCard } from "../components/DeleteCard";
import { TextField } from "../components/Field";
import { ModelField } from "../components/ModelField";
import { Notice } from "../components/Notice";
import { Opened } from "../components/Opened";
import { Page } from "../components/Page";
import { PlaybookField } from "../components/PlaybookField";
import { Tabs } from "../components/Stat";
import { createFormFailure } from "../failure";
import { keepFocus, moved, passFocus } from "../focus";
import { useNav } from "../nav";
import { Hooks } from "./Hooks";

const PICK_FOR_ME = { value: "", label: "The only model connected" };

type Tab = "steps" | "hooks";
const TABS: { key: Tab; label: string }[] = [
  { key: "steps", label: "Steps" },
  { key: "hooks", label: "Hooks" },
];

export interface WorkflowEditorProps {
  name: string | null;
}

export function WorkflowEditor(props: WorkflowEditorProps) {
  return (
    <Opened name={props.name} kind="Workflow" back={{ to: "workflows" }} list={api.workflows}>
      {(original) => <Editor original={original} />}
    </Opened>
  );
}

function blankStep(kind: api.StepKind, number: number): api.StepSpec {
  return {
    name: kind === "approval" ? "Approve" : `Step ${number}`,
    kind,
    model: null,
    instruction: "",
  };
}

const STEP_FIELDS: Record<api.StepKind, readonly (keyof api.StepSpec)[]> = {
  model: ["name", "playbook", "model", "instruction"],
  approval: ["name"],
};

function fieldsOnScreen(steps: api.StepSpec[]): string[] {
  return [
    "/name",
    "/description",
    ...steps.flatMap((step, at) => STEP_FIELDS[step.kind].map((key) => `/steps/${at}/${key}`)),
  ];
}

function Editor(props: { original: api.Workflow | undefined }) {
  const go = useNav();
  const [models] = createResource(api.models);
  const original = untrack(() => props.original);
  const [name, setName] = createSignal(original?.name ?? "");
  const [description, setDescription] = createSignal(original?.description ?? "");
  const [draft, setDraft] = createStore({
    steps: original?.steps.map((step) => ({ ...step })) ?? [blankStep("model", 1)],
  });
  const [busy, setBusy] = createSignal(false);
  const [tab, setTab] = createSignal<Tab>("steps");
  const failure = createFormFailure(() => fieldsOnScreen(draft.steps));
  const [playbooks] = createResource(api.playbooks);

  const typed = (field: string, set: (value: string) => void) => (value: string) => {
    set(value);
    failure.clearAt(field);
  };
  const update = (index: number, change: Partial<api.StepSpec>) => {
    setDraft("steps", index, change);
    for (const key of Object.keys(change)) failure.clearAt(`/steps/${index}/${key}`);
  };
  const move = (index: number, by: number) => {
    const refocus = keepFocus();
    failure.clearInside("/steps");
    setDraft("steps", (all) => moved(all, index, by));
    refocus();
  };
  const remove = (index: number) => {
    const pass = passFocus();
    failure.clearInside("/steps");
    setDraft("steps", (all) => all.filter((_, at) => at !== index));
    pass();
  };
  const add = (kind: api.StepKind) =>
    setDraft("steps", (all) => [...all, blankStep(kind, all.length + 1)]);

  const save = async (thenRun: boolean) => {
    setBusy(true);
    try {
      const saved = await api.saveWorkflow({
        name: name(),
        description: description(),
        steps: draft.steps.map((step) => ({ ...step })),
        ...(props.original ? { replaces: props.original.name } : {}),
      });
      go(thenRun ? { to: "workflows", launch: saved.name } : { to: "workflows" });
    } catch (error) {
      failure.fail(error);
      setBusy(false);
    }
  };

  const deleteWorkflow = async () => {
    if (!props.original) return;
    try {
      await api.removeWorkflow(props.original.name);
      go({ to: "workflows" });
    } catch (error) {
      failure.fail(error);
    }
  };

  return (
    <Page
      title={props.original ? props.original.name : "New Workflow"}
      lead="Steps run top to bottom. Each model step works on what the step above produced."
      actions={
        <>
          <Button icon="back" onClick={() => go({ to: "workflows" })}>
            Back
          </Button>
          <Button disabled={busy()} onClick={() => void save(false)}>
            Save
          </Button>
          <Button kind="primary" icon="play" disabled={busy()} onClick={() => void save(true)}>
            Save and Run
          </Button>
        </>
      }
    >
      <Show when={failure.banner()}>{(message) => <Notice kind="error">{message()}</Notice>}</Show>
      <Show when={playbooks.error}>
        {(error) => (
          <Notice kind="error">
            Couldn't load the playbooks. {api.failureOf(error()).message}
          </Notice>
        )}
      </Show>
      <Show when={original}>
        {(saved) => (
          <>
            <Tabs tabs={TABS} current={tab()} onSelect={setTab} />
            <Show when={tab() === "hooks"}>
              <Hooks workflow={saved().name} />
            </Show>
          </>
        )}
      </Show>
      <Show when={tab() === "steps"}>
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
              placeholder="Pulls the terms out of a contract and flags risks"
              error={failure.errorAt("/description")}
            />
          </div>
        </Card>
        <div class="steps">
          <For each={draft.steps}>
            {(step, index) => {
              const controls = (
                <StepControls
                  first={index() === 0}
                  last={index() === draft.steps.length - 1}
                  onMove={(by) => move(index(), by)}
                  onRemove={() => remove(index())}
                />
              );
              const errorAt = (key: keyof api.StepSpec) =>
                failure.errorAt(`/steps/${index()}/${key}`);
              const onChange = (change: Partial<api.StepSpec>) => update(index(), change);
              return (
                <Show
                  when={step.kind === "model"}
                  fallback={
                    <ApprovalCheckpoint
                      step={step}
                      number={index() + 1}
                      controls={controls}
                      errorAt={errorAt}
                      onChange={onChange}
                    />
                  }
                >
                  <StepCard
                    step={step}
                    number={index() + 1}
                    controls={controls}
                    models={api.loaded(models)?.models ?? []}
                    playbooks={api.loaded(playbooks) ?? []}
                    errorAt={errorAt}
                    onChange={onChange}
                  />
                </Show>
              );
            }}
          </For>
        </div>
        <div class="row">
          <Button icon="plus" onClick={() => add("model")}>
            Add a Model Step
          </Button>
          <Button icon="plus" onClick={() => add("approval")}>
            Add an Approval
          </Button>
        </div>
        <Show when={props.original}>
          <DeleteCard
            thing="Workflow"
            detail="Its past runs stay in Runs."
            onDelete={deleteWorkflow}
          />
        </Show>
      </Show>
    </Page>
  );
}

interface StepControlsProps {
  first: boolean;
  last: boolean;
  onMove: (by: number) => void;
  onRemove: () => void;
}

function StepControls(props: StepControlsProps) {
  return (
    <div class="row">
      <Button
        kind="quiet"
        icon="up"
        label="Move up"
        disabled={props.first}
        onClick={() => props.onMove(-1)}
      />
      <Button
        kind="quiet"
        icon="down"
        label="Move down"
        disabled={props.last}
        onClick={() => props.onMove(1)}
      />
      <Button kind="quiet" icon="trash" label="Remove step" onClick={() => props.onRemove()} />
    </div>
  );
}

interface StepEditProps {
  step: api.StepSpec;
  number: number;
  controls: JSX.Element;
  errorAt: (key: keyof api.StepSpec) => string | undefined;
  onChange: (change: Partial<api.StepSpec>) => void;
}

function ApprovalCheckpoint(props: StepEditProps) {
  return (
    <Card approval>
      <div class="step-head">
        <div>
          <div class="step-meta">Step {props.number}</div>
          <div>The run waits here for your approval. Rejecting ends the run.</div>
        </div>
        {props.controls}
      </div>
      <TextField
        label="Name"
        value={props.step.name}
        onInput={(name) => props.onChange({ name })}
        hint="Approvals and the run's page show it while the run waits here."
        error={props.errorAt("name")}
      />
    </Card>
  );
}

interface StepCardProps extends StepEditProps {
  models: api.Model[];
  playbooks: api.Playbook[];
}

function StepCard(props: StepCardProps) {
  const firstModel = () => {
    const model = api.playbookModel(props.playbooks, props.step.playbook);
    return model
      ? { value: PICK_FOR_ME.value, label: `The playbook's model, ${model}` }
      : PICK_FOR_ME;
  };
  return (
    <Card>
      <div class="step-head">
        <span class="step-meta">Step {props.number}</span>
        {props.controls}
      </div>
      <TextField
        label="Name"
        value={props.step.name}
        onInput={(name) => props.onChange({ name })}
        error={props.errorAt("name")}
      />
      <PlaybookField
        label="Who does it"
        playbooks={props.playbooks}
        value={props.step.playbook ?? ""}
        hint="Pick a playbook to give the model a role and its own tools."
        error={props.errorAt("playbook")}
        onChange={(playbook) => props.onChange({ playbook: playbook === "" ? null : playbook })}
      />
      <ModelField
        models={props.models}
        value={props.step.model ?? PICK_FOR_ME.value}
        first={firstModel()}
        onChange={(model) => props.onChange({ model: model === PICK_FOR_ME.value ? null : model })}
        error={props.errorAt("model")}
      />
      <TextField
        label="Goal"
        multiline
        value={props.step.instruction}
        onInput={(instruction) => props.onChange({ instruction })}
        placeholder="Pull out every date, amount and party."
        hint="What this step should achieve. The model gets it with the step's input."
        error={props.errorAt("instruction")}
      />
    </Card>
  );
}
