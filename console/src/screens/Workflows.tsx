import { For, Show, createResource, createSignal, untrack } from "solid-js";

import * as api from "../api";
import { Button } from "../components/Button";
import { Card, Row, RowList } from "../components/Card";
import { TextField } from "../components/Field";
import { Notice } from "../components/Notice";
import { Page } from "../components/Page";
import { RunStatusBadge } from "../components/Status";
import { createFormFailure } from "../failure";
import { LIVE_MS, every, useNav } from "../nav";
import { ago, nowSeconds, plural } from "../text";

const INPUT = "/input";
const TURNS = "/max_turns";
const TURNS_WANTED = `Enter a whole number from 1 to ${api.MAX_TURNS}, or leave it blank.`;

function turnsFrom(text: string): number | null | undefined {
  const given = text.trim();
  if (given === "") return null;
  const turns = Number(given);
  return /^\d+$/.test(given) && turns >= 1 && turns <= api.MAX_TURNS ? turns : undefined;
}

export interface WorkflowsProps {
  launch?: string | undefined;
}

export function Workflows(props: WorkflowsProps) {
  const go = useNav();
  const [workflows, { refetch }] = createResource(api.workflows, {
    storage: api.reconcileBy<api.Workflow[]>("name"),
  });
  const [launching, setLaunching] = createSignal(untrack(() => props.launch));
  every(LIVE_MS, () => void refetch());

  return (
    <Page
      title="Workflows"
      lead="Reusable chains of model steps and approvals. Any agent connected to Synevyr can run them."
      actions={
        <Button kind="primary" icon="plus" onClick={() => go({ to: "workflow", name: null })}>
          New Workflow
        </Button>
      }
    >
      <Show when={launching()}>
        {(name) => <Launcher workflow={name()} onClose={() => setLaunching()} />}
      </Show>
      <Show when={api.loaded(workflows)}>
        {(list) => (
          <Show
            when={list().length > 0}
            fallback={
              <Card
                icon="workflows"
                title="No workflows yet"
                detail="Make one to chain models and approvals."
              />
            }
          >
            <Card>
              <RowList>
                <For each={list()}>
                  {(workflow) => (
                    <Row
                      lead={
                        workflow.last_run ? (
                          <RunStatusBadge status={workflow.last_run.status} />
                        ) : (
                          <span class="status status-quiet">Never run</span>
                        )
                      }
                      title={workflow.name}
                      detail={[workflow.description, plural(workflow.steps.length, "step")]
                        .filter((part) => part !== "")
                        .join(" · ")}
                      onOpen={() => go({ to: "workflow", name: workflow.name })}
                      trail={
                        <>
                          <span>
                            {workflow.last_run
                              ? `Ran ${ago(workflow.last_run.started_at, nowSeconds()).toLowerCase()}`
                              : ""}
                          </span>
                          <Button icon="play" onClick={() => setLaunching(workflow.name)}>
                            Run
                          </Button>
                        </>
                      }
                    />
                  )}
                </For>
              </RowList>
            </Card>
          </Show>
        )}
      </Show>
      <Show when={workflows.error}>
        {(error) => <Notice kind="error">{api.failureOf(error()).message}</Notice>}
      </Show>
    </Page>
  );
}

interface LauncherProps {
  workflow: string;
  onClose: () => void;
}

function Launcher(props: LauncherProps) {
  const go = useNav();
  const [input, setInput] = createSignal("");
  const [turns, setTurns] = createSignal("");
  const [busy, setBusy] = createSignal(false);
  const failure = createFormFailure(() => [INPUT, TURNS]);

  const start = async () => {
    if (busy()) return;
    const maxTurns = turnsFrom(turns());
    if (maxTurns === undefined) {
      failure.fail({ message: TURNS_WANTED, field: TURNS });
      return;
    }
    setBusy(true);
    try {
      const run = await api.runWorkflow(props.workflow, input(), maxTurns);
      go({ to: "run", id: run.id });
    } catch (error) {
      failure.fail(error);
      setBusy(false);
    }
  };

  return (
    <Card
      icon="play"
      title={`Run ${props.workflow}`}
      detail="The first step works on what you give it here."
      actions={<Button kind="quiet" icon="cross" label="Close" onClick={() => props.onClose()} />}
    >
      <TextField
        label="Input"
        multiline
        value={input()}
        onInput={(value) => {
          setInput(value);
          failure.clearAt(INPUT);
        }}
        onSubmit={() => void start()}
        placeholder="Enter to start, Shift and Enter for a new line"
        error={failure.errorAt(INPUT)}
      />
      <TextField
        label="Turns per step"
        value={turns()}
        onInput={(value) => {
          setTurns(value);
          failure.clearAt(TURNS);
        }}
        hint={`Leave it blank and each step answers once. Give a number from 1 to ${api.MAX_TURNS} and each step works toward its goal for up to that many turns, until the model reports the goal met.`}
        error={failure.errorAt(TURNS)}
      />
      <div class="row">
        <Button kind="primary" icon="play" disabled={busy()} onClick={() => void start()}>
          Start Run
        </Button>
      </div>
      <Show when={failure.banner()}>{(message) => <Notice kind="error">{message()}</Notice>}</Show>
    </Card>
  );
}
