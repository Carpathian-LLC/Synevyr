import { Index, Show, createResource, createSignal, untrack } from "solid-js";

import * as api from "../api";
import { Button } from "../components/Button";
import { Card } from "../components/Card";
import { SelectField, TextField } from "../components/Field";
import { Notice } from "../components/Notice";
import { Page } from "../components/Page";
import { Tabs } from "../components/Stat";
import { useNav } from "../nav";

const PICK_FOR_ME = "";

export interface WorkflowEditorProps {
  name: string | null;
}

export function WorkflowEditor(props: WorkflowEditorProps) {
  const [existing] = createResource(
    () => props.name,
    async (name) => (await api.workflows()).find((workflow) => workflow.name === name),
  );
  return (
    <>
      <Show when={props.name === null || existing.state === "ready"}>
        <Editor original={existing()} />
      </Show>
      <Show when={existing.error}>
        {(error) => (
          <Page title={props.name ?? "Workflow"} lead="This workflow couldn't be opened.">
            <Notice kind="error">{api.failureOf(error()).message}</Notice>
          </Page>
        )}
      </Show>
    </>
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

function Editor(props: { original: api.Workflow | undefined }) {
  const go = useNav();
  const [models] = createResource(api.models);
  const original = untrack(() => props.original);
  const [name, setName] = createSignal(original?.name ?? "");
  const [description, setDescription] = createSignal(original?.description ?? "");
  const [steps, setSteps] = createSignal<api.StepSpec[]>(
    original?.steps ?? [blankStep("model", 1)],
  );
  const [busy, setBusy] = createSignal(false);
  const [failure, setFailure] = createSignal<string>();
  const [deleting, setDeleting] = createSignal(false);

  const modelChoices = () => [
    { value: PICK_FOR_ME, label: "The only model connected" },
    ...(api.loaded(models)?.models ?? []).map((m) => ({
      value: `${m.provider}/${m.id}`,
      label: `${m.provider}/${m.id}`,
    })),
  ];

  const update = (index: number, change: Partial<api.StepSpec>) =>
    setSteps((all) => all.map((step, at) => (at === index ? { ...step, ...change } : step)));
  const move = (index: number, by: number) =>
    setSteps((all) => {
      const next = [...all];
      const [step] = next.splice(index, 1);
      if (step) next.splice(index + by, 0, step);
      return next;
    });
  const remove = (index: number) => setSteps((all) => all.filter((_, at) => at !== index));
  const add = (kind: api.StepKind) => setSteps((all) => [...all, blankStep(kind, all.length + 1)]);

  const save = async (thenRun: boolean) => {
    setBusy(true);
    setFailure();
    try {
      const saved = await api.saveWorkflow({
        name: name(),
        description: description(),
        steps: steps(),
      });
      if (props.original && props.original.name !== saved.name) {
        await api.removeWorkflow(props.original.name);
      }
      go(thenRun ? { to: "workflows", launch: saved.name } : { to: "workflows" });
    } catch (error) {
      setFailure(api.failureOf(error).message);
      setBusy(false);
    }
  };

  const deleteWorkflow = async () => {
    if (!props.original) return;
    try {
      await api.removeWorkflow(props.original.name);
      go({ to: "workflows" });
    } catch (error) {
      setFailure(api.failureOf(error).message);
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
      <Show when={failure()}>{(message) => <Notice kind="error">{message()}</Notice>}</Show>
      <Card>
        <div class="form-pair">
          <TextField label="Name" value={name()} onInput={setName} placeholder="Contract review" />
          <TextField
            label="What it's for (optional)"
            value={description()}
            onInput={setDescription}
            placeholder="Pulls the terms out of a contract and flags risks"
          />
        </div>
      </Card>
      <div class="steps">
        <Index each={steps()}>
          {(step, index) => (
            <StepCard
              step={step()}
              number={index + 1}
              first={index === 0}
              last={index === steps().length - 1}
              choices={modelChoices()}
              onChange={(change) => update(index, change)}
              onMove={(by) => move(index, by)}
              onRemove={() => remove(index)}
            />
          )}
        </Index>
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
        <Card
          title="Delete This Workflow"
          detail="Its past runs stay in Runs."
          actions={
            <Show
              when={deleting()}
              fallback={
                <Button kind="danger" onClick={() => setDeleting(true)}>
                  Delete
                </Button>
              }
            >
              <div class="row">
                <Button onClick={() => setDeleting(false)}>Cancel</Button>
                <Button kind="danger" onClick={() => void deleteWorkflow()}>
                  Delete Workflow
                </Button>
              </div>
            </Show>
          }
        />
      </Show>
    </Page>
  );
}

interface StepCardProps {
  step: api.StepSpec;
  number: number;
  first: boolean;
  last: boolean;
  choices: { value: string; label: string }[];
  onChange: (change: Partial<api.StepSpec>) => void;
  onMove: (by: number) => void;
  onRemove: () => void;
}

function StepCard(props: StepCardProps) {
  const isModel = () => props.step.kind === "model";
  return (
    <section class="card" classList={{ "step-approval": !isModel() }}>
      <div class="step-head">
        <div class="row">
          <span class="step-meta">Step {props.number}</span>
          <Tabs
            tabs={[
              { key: "model", label: "Model" },
              { key: "approval", label: "Approval" },
            ]}
            current={props.step.kind}
            onSelect={(kind: api.StepKind) =>
              props.onChange(
                kind === "approval" ? { kind, model: null, instruction: "" } : { kind },
              )
            }
          />
        </div>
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
      </div>
      <TextField
        label="Name"
        value={props.step.name}
        onInput={(name) => props.onChange({ name })}
      />
      <Show
        when={isModel()}
        fallback={
          <div class="step-meta">
            The run stops here until you approve what the steps above produced. Rejecting ends the
            run.
          </div>
        }
      >
        <SelectField
          label="Model"
          value={props.step.model ?? PICK_FOR_ME}
          choices={props.choices}
          onChange={(model) => props.onChange({ model: model === PICK_FOR_ME ? null : model })}
        />
        <TextField
          label="Instruction"
          multiline
          value={props.step.instruction}
          onInput={(instruction) => props.onChange({ instruction })}
          placeholder="Pull out every date, amount and party."
          hint="Sent to the model as its instructions. The step's input follows it."
        />
      </Show>
    </section>
  );
}
