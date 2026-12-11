import { For, Show, createResource } from "solid-js";

import * as api from "../api";
import { Button } from "../components/Button";
import { Card, Row, RowList } from "../components/Card";
import { Notice } from "../components/Notice";
import { Page } from "../components/Page";
import { Progress, Stat, StatRow } from "../components/Stat";
import { RunStatusBadge } from "../components/Status";
import { StopFailures, StopRun, createStopFailure, stoppable } from "../components/StopRun";
import { WorkspaceCard } from "../components/WorkspaceCard";
import { LIVE_MS, every, useNav } from "../nav";
import { ago, nowSeconds } from "../text";
import { useWorkspaces } from "../workspace";

const DAY = 24 * 60 * 60;

export function Home() {
  const go = useNav();
  const choice = useWorkspaces();
  const [runs, { refetch: refetchRuns }] = createResource(() => api.runs(), {
    storage: api.reconcileBy<api.RunSummary[]>("id"),
  });
  const [providers] = createResource(api.providers);
  every(LIVE_MS, () => {
    void refetchRuns();
  });

  const all = () => api.loaded(runs) ?? [];
  const today = () =>
    all().filter((run) => (run.finished_at ?? run.started_at) >= nowSeconds() - DAY);
  const waiting = () => all().filter((run) => run.status === "waiting");
  const running = () => all().filter((run) => run.status === "running");
  const failedToday = () => today().filter((run) => run.status === "failed");
  const needsYou = () => [...waiting(), ...failedToday()];
  const counted = (list: api.RunSummary[]) => (api.loaded(runs) ? list.length : undefined);
  const stopFailure = createStopFailure(all);

  return (
    <Page
      title="Overview"
      lead="What's waiting on you and what's running."
      actions={
        <Button kind="primary" icon="plus" onClick={() => go({ to: "playbook", name: null })}>
          New Playbook
        </Button>
      }
    >
      <StopFailures of={stopFailure} />
      <Show when={choice?.current()}>
        {(workspace) => <WorkspaceCard workspace={workspace()} />}
      </Show>
      <Show when={choice && api.loaded(choice.listed)?.length === 0}>
        <Card
          icon="workspaces"
          title="No workspaces yet"
          detail="Make one with the switcher at the top of the sidebar."
        />
      </Show>
      <Show when={api.loaded(providers)?.length === 0}>
        <Card
          icon="connections"
          title="Connect a Provider First"
          detail="Connect OpenAI, Anthropic, Ollama or another AI service to get started."
          actions={
            <Button kind="primary" onClick={() => go({ to: "connections" })}>
              Connect a Provider
            </Button>
          }
        />
      </Show>
      <StatRow>
        <Stat
          icon="approvals"
          label="Needs you"
          value={counted(waiting())}
          tone={waiting().length > 0 ? "waiting" : undefined}
          detail="Runs waiting for approval"
          onOpen={() => go({ to: "approvals" })}
        />
        <Stat
          icon="runs"
          label="Running"
          value={counted(running())}
          tone={running().length > 0 ? "running" : undefined}
          detail="Working right now"
          onOpen={() => go({ to: "runs" })}
        />
        <Stat
          icon="check"
          label="Succeeded today"
          value={counted(today().filter((run) => run.status === "succeeded"))}
          detail="In the last 24 hours"
        />
        <Stat
          icon="alert"
          label="Failed today"
          value={counted(failedToday())}
          tone={failedToday().length > 0 ? "error" : undefined}
          detail="In the last 24 hours"
        />
      </StatRow>
      <div class="card-grid">
        <Card
          icon="approvals"
          title="Needs you"
          detail="Approvals waiting, and runs that failed today."
        >
          <Show when={api.loaded(runs)}>
            <Show
              when={needsYou().length > 0}
              fallback={<div class="empty">Nothing needs you. Every run is on track.</div>}
            >
              <RowList>
                <For each={needsYou()}>
                  {(run) => (
                    <Row
                      lead={<RunStatusBadge status={run.status} />}
                      title={api.runName(run)}
                      detail={run.error ?? `Run ${run.id}, started by ${run.controller}`}
                      trail={
                        <>
                          <span>{ago(run.started_at, nowSeconds())}</span>
                          <Show when={stoppable(run.status)}>
                            <StopRun
                              id={run.id}
                              onStopped={() => refetchRuns()}
                              onFailed={stopFailure.onFailed(run.id)}
                            />
                          </Show>
                        </>
                      }
                      onOpen={() => go({ to: "run", id: run.id })}
                    />
                  )}
                </For>
              </RowList>
            </Show>
          </Show>
        </Card>
        <Card icon="runs" title="Running Now" detail="Each step updates as it works.">
          <Show when={api.loaded(runs)}>
            <Show
              when={running().length > 0}
              fallback={<div class="empty">No runs are working.</div>}
            >
              <RowList>
                <For each={running()}>
                  {(run) => (
                    <Row
                      title={api.runName(run)}
                      onOpen={() => go({ to: "run", id: run.id })}
                      trail={
                        <StopRun
                          id={run.id}
                          onStopped={() => refetchRuns()}
                          onFailed={stopFailure.onFailed(run.id)}
                        />
                      }
                    >
                      <Progress done={run.steps_done} total={run.steps_total} />
                    </Row>
                  )}
                </For>
              </RowList>
            </Show>
          </Show>
        </Card>
      </div>
      <Show when={runs.error}>
        {(error) => <Notice kind="error">{api.failureOf(error()).message}</Notice>}
      </Show>
    </Page>
  );
}
