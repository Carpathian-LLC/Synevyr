import { For, Show, createResource, createSignal } from "solid-js";

import * as api from "../api";
import { Button } from "../components/Button";
import { Card, CardList } from "../components/Card";
import { Compare } from "../components/Compare";
import { SelectField } from "../components/Field";
import { Notice } from "../components/Notice";
import { Revealed } from "../components/Revealed";
import { Swap } from "../components/Swap";
import { passFocus } from "../focus";

const NO_RUN = { value: "", label: "No run, the playbook alone" };
const RUN_FIELD = "/run";

export interface SuggestionsProps {
  playbook: string;
  onKept: (playbook: api.Playbook) => void;
}

function finishedRuns(playbook: string, workflows: api.Workflow[], runs: api.RunSummary[]) {
  const using = new Set(
    workflows
      .filter((workflow) => workflow.steps.some((step) => step.playbook === playbook))
      .map((workflow) => workflow.name),
  );
  return runs
    .filter((run) => run.finished_at !== null && using.has(run.workflow))
    .map((run) => ({ value: String(run.id), label: `Run ${run.id} of ${run.workflow}` }));
}

export function Suggestions(props: SuggestionsProps) {
  const [waiting, { refetch }] = createResource(() => props.playbook, api.suggestions, {
    storage: api.reconcileBy<api.Suggestion[]>("id"),
  });
  const [runs] = createResource(() => api.runs());
  const [workflows] = createResource(api.workflows);
  const [run, setRun] = createSignal(NO_RUN.value);
  const [request, setRequest] = createSignal<string>();
  const [failure, setFailure] = createSignal<api.Failure>();
  const [problem, setProblem] = createSignal<string>();
  const [saved, setSaved] = createSignal<string>();

  const choices = () => [
    NO_RUN,
    ...finishedRuns(props.playbook, api.loaded(workflows) ?? [], api.loaded(runs) ?? []),
  ];
  const runError = () => (failure()?.field === RUN_FIELD ? failure()?.message : undefined);
  const askError = () => (failure()?.field === RUN_FIELD ? undefined : failure()?.message);

  const ask = async () => {
    if (request() !== undefined) return;
    const id = crypto.randomUUID();
    setRequest(id);
    setFailure();
    setSaved();
    try {
      await api.suggestPlaybook(id, props.playbook, run() === NO_RUN.value ? null : Number(run()));
      await api.refreshed(refetch);
    } catch (error) {
      const failed = api.failureOf(error);
      if (failed.code !== api.CANCELLED) setFailure(failed);
    }
    setRequest();
  };
  const cancel = () => {
    const id = request();
    if (id !== undefined) void api.cancel(id);
  };

  const acting = new Set<number>();
  const act = async (id: number, what: "keep" | "discard") => {
    if (acting.has(id)) return;
    acting.add(id);
    const pass = passFocus();
    setProblem();
    setSaved();
    try {
      if (what === "keep") {
        const kept = await api.keepSuggestion(id);
        props.onKept(kept);
        setSaved(kept.name);
      } else await api.discardSuggestion(id);
    } catch (error) {
      setProblem(`Couldn't ${what} the suggestion. ${api.failureOf(error).message}`);
    }
    await api.refreshed(refetch);
    acting.delete(id);
    pass();
  };

  return (
    <>
      <Card
        title="Ask for Suggestions"
        detail="A model reads this playbook, and a finished run that used it if you pick one, then suggests changes to its description, instructions and skills, each with a reason. It can't suggest tools, pre-authorizations or a model, and nothing changes until you press Keep."
      >
        <SelectField
          label="Run to learn from (optional)"
          value={run()}
          choices={choices()}
          hint="Finished runs of workflows with a step that uses this playbook."
          error={runError()}
          onChange={(value) => {
            setRun(value);
            setFailure();
          }}
        />
        <div class="row">
          <Swap
            when={request() !== undefined}
            fallback={
              <Button kind="primary" onClick={() => void ask()}>
                Ask for Suggestions
              </Button>
            }
          >
            <Button kind="secondary" onClick={cancel}>
              Cancel
            </Button>
          </Swap>
          <Show when={request()}>
            <span class="step-meta">The model is reading the playbook.</span>
          </Show>
          <Show when={saved()}>
            {(name) => (
              <span class="step-meta" role="status">
                {`Kept and saved to ${name()}.`}
              </span>
            )}
          </Show>
        </div>
      </Card>
      <Show when={askError()}>
        {(message) => <Notice kind="error">{`Couldn't get suggestions. ${message()}`}</Notice>}
      </Show>
      <Show when={problem()}>{(message) => <Notice kind="error">{message()}</Notice>}</Show>
      <Show when={waiting.error}>
        {(error) => (
          <Notice kind="error">
            Couldn't load the suggestions. {api.failureOf(error()).message}
          </Notice>
        )}
      </Show>
      <Show when={api.loaded(waiting)}>
        {(listed) => (
          <Show
            when={listed().length > 0}
            fallback={
              <Card
                title="No suggestions yet"
                detail="Ask for suggestions above. Each one waits here until you keep or discard it."
              />
            }
          >
            <CardList>
              <For each={listed()}>
                {(suggestion) => (
                  <SuggestionCard
                    suggestion={suggestion}
                    onKeep={() => void act(suggestion.id, "keep")}
                    onDiscard={() => void act(suggestion.id, "discard")}
                  />
                )}
              </For>
            </CardList>
          </Show>
        )}
      </Show>
    </>
  );
}

interface Changed {
  label: string;
  now: string;
  suggested: string;
}

function changesIn(suggestion: api.Suggestion): Changed[] {
  const { was, change } = suggestion;
  const changed: Changed[] = [];
  if (change.description !== undefined) {
    changed.push({ label: "Description", now: was.description, suggested: change.description });
  }
  if (change.instructions !== undefined) {
    changed.push({ label: "Instructions", now: was.instructions, suggested: change.instructions });
  }
  if (change.skills !== undefined) {
    changed.push({
      label: "Skills",
      now: was.skills.join("\n"),
      suggested: change.skills.join("\n"),
    });
  }
  return changed;
}

interface SuggestionCardProps {
  suggestion: api.Suggestion;
  onKeep: () => void;
  onDiscard: () => void;
}

function SuggestionCard(props: SuggestionCardProps) {
  const from = () => props.suggestion.run;
  return (
    <Card
      title={`Suggestion ${props.suggestion.id}`}
      detail={
        from() === undefined
          ? "Drawn from the playbook alone."
          : `Drawn from the playbook and run ${String(from())}.`
      }
      actions={
        <div class="row">
          <Button kind="primary" onClick={() => props.onKeep()}>
            Keep
          </Button>
          <Button onClick={() => props.onDiscard()}>Discard</Button>
        </div>
      }
    >
      <div class="compare">
        <div class="step-name">Why</div>
        <div class="goal-summary">
          <Revealed text={props.suggestion.reason} />
        </div>
      </div>
      <For each={changesIn(props.suggestion)}>
        {(changed) => (
          <Compare label={changed.label} now={changed.now} suggested={changed.suggested} />
        )}
      </For>
    </Card>
  );
}
