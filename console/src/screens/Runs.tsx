import { For, Show, createSignal } from "solid-js";

import * as api from "../api";
import { Button } from "../components/Button";
import { Card, Row, RowList } from "../components/Card";
import { Confirm } from "../components/Confirm";
import { NewRun } from "../components/NewRun";
import { Notice } from "../components/Notice";
import { Page } from "../components/Page";
import { Progress, Tabs } from "../components/Stat";
import { RunStatusBadge } from "../components/Status";
import { StopFailures, StopRun, createStopFailure, stoppable } from "../components/StopRun";
import { LIVE_MS, every, useNav } from "../nav";
import { ago, nowSeconds } from "../text";
import { createWorkspaceRuns, useWorkspaces } from "../workspace";

type Filter = "all" | api.RunStatus;

const FILTERS: { key: Filter; label: string }[] = [
  { key: "all", label: "All" },
  { key: "running", label: "Running" },
  { key: "waiting", label: "Needs you" },
  { key: "failed", label: "Failed" },
  { key: "succeeded", label: "Succeeded" },
];

export function Runs() {
  const go = useNav();
  const choice = useWorkspaces();
  const [runs, { refetch }] = createWorkspaceRuns(choice);
  const [filter, setFilter] = createSignal<Filter>("all");
  const [failed, setFailed] = createSignal<string>();
  const [starting, setStarting] = createSignal(false);
  every(LIVE_MS, () => void refetch());

  const all = () => api.loaded(runs) ?? [];
  const stopFailure = createStopFailure(all);
  const shown = () => all().filter((run) => filter() === "all" || run.status === filter());
  const counted = (key: Filter) => {
    if (!api.loaded(runs)) return undefined;
    return key === "all" ? all().length : all().filter((run) => run.status === key).length;
  };
  const tabs = () => FILTERS.map((tab) => ({ ...tab, count: counted(tab.key) }));
  const finished = () => all().filter((run) => !stoppable(run.status));
  const removing = (what: string, work: () => Promise<null>) => {
    setFailed(undefined);
    work()
      .catch((error: unknown) =>
        setFailed(`Couldn't delete ${what}. ${api.failureOf(error).message}`),
      )
      .finally(() => void refetch());
  };
  const clear = () => {
    const workspace = choice?.current();
    if (workspace) removing("the history", () => api.clearRuns(workspace.id));
  };

  return (
    <Page
      title="Runs"
      lead="Runs in this workspace, newest first."
      actions={
        <>
          <Show when={choice?.current() && finished().length > 0}>
            <Confirm
              label="Clear History"
              confirm="Delete Finished Runs"
              kind="secondary"
              onConfirm={clear}
            />
          </Show>
          <Show when={choice?.current()}>
            <Button kind="primary" icon="play" onClick={() => setStarting(true)}>
              New Run
            </Button>
          </Show>
        </>
      }
    >
      <Show when={starting() && choice?.current()}>
        {(current) => <NewRun workspace={current().id} onClose={() => setStarting(false)} />}
      </Show>
      <StopFailures of={stopFailure} />
      <Show when={failed()}>{(message) => <Notice kind="error">{message()}</Notice>}</Show>
      <Tabs tabs={tabs()} current={filter()} onSelect={setFilter} />
      <Card>
        <Show
          when={shown().length > 0}
          fallback={
            <Show when={api.loaded(runs)}>
              <div class="empty">
                {all().length === 0
                  ? "No runs yet. Choose New Run to start one."
                  : "No runs match."}
              </div>
            </Show>
          }
        >
          <RowList>
            <For each={shown()}>
              {(run) => (
                <Row
                  lead={<RunStatusBadge status={run.status} />}
                  title={api.runName(run)}
                  detail={run.error ?? `Run ${run.id}, started by ${run.controller}`}
                  onOpen={() => go({ to: "run", id: run.id })}
                  trail={
                    <>
                      <Show
                        when={run.status === "running"}
                        fallback={<span>{`${run.steps_done} of ${run.steps_total} steps`}</span>}
                      >
                        <Progress done={run.steps_done} total={run.steps_total} />
                      </Show>
                      <span>{ago(run.started_at, nowSeconds())}</span>
                      <Show
                        when={stoppable(run.status)}
                        fallback={
                          <Confirm
                            label="Delete"
                            confirm="Delete Run"
                            kind="quiet"
                            onConfirm={() => removing(`run ${run.id}`, () => api.deleteRun(run.id))}
                          />
                        }
                      >
                        <StopRun
                          id={run.id}
                          onStopped={() => refetch()}
                          onFailed={stopFailure.onFailed(run.id)}
                        />
                      </Show>
                    </>
                  }
                />
              )}
            </For>
          </RowList>
        </Show>
      </Card>
      <Show when={runs.error}>
        {(error) => <Notice kind="error">{api.failureOf(error()).message}</Notice>}
      </Show>
    </Page>
  );
}
