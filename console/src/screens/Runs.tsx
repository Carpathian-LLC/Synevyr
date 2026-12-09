import { For, Show, createResource, createSignal } from "solid-js";

import * as api from "../api";
import { Card, Row, RowList } from "../components/Card";
import { Notice } from "../components/Notice";
import { Page } from "../components/Page";
import { Progress, Tabs } from "../components/Stat";
import { RunStatusBadge } from "../components/Status";
import { StopFailures, StopRun, createStopFailure, stoppable } from "../components/StopRun";
import { LIVE_MS, every, useNav } from "../nav";
import { ago, nowSeconds } from "../text";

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
  const [runs, { refetch }] = createResource(() => api.runs(), {
    storage: api.reconcileBy<api.RunSummary[]>("id"),
  });
  const [filter, setFilter] = createSignal<Filter>("all");
  every(LIVE_MS, () => void refetch());

  const all = () => api.loaded(runs) ?? [];
  const stopFailure = createStopFailure(all);
  const shown = () => all().filter((run) => filter() === "all" || run.status === filter());
  const counted = (key: Filter) => {
    if (!api.loaded(runs)) return undefined;
    return key === "all" ? all().length : all().filter((run) => run.status === key).length;
  };
  const tabs = () => FILTERS.map((tab) => ({ ...tab, count: counted(tab.key) }));

  return (
    <Page title="Runs" lead="Every run on this machine, newest first, whoever started it.">
      <StopFailures of={stopFailure} />
      <Tabs tabs={tabs()} current={filter()} onSelect={setFilter} />
      <Card>
        <Show
          when={shown().length > 0}
          fallback={
            <Show when={api.loaded(runs)}>
              <div class="empty">
                {all().length === 0 ? "No runs yet. Start one from Workflows." : "No runs match."}
              </div>
            </Show>
          }
        >
          <RowList>
            <For each={shown()}>
              {(run) => (
                <Row
                  lead={<RunStatusBadge status={run.status} />}
                  title={run.workflow}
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
                      <Show when={stoppable(run.status)}>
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
