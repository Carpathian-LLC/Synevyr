import { For, Show, createResource } from "solid-js";

import * as api from "../api";
import { Button } from "../components/Button";
import { Card, Row, RowList } from "../components/Card";
import { Notice } from "../components/Notice";
import { Page } from "../components/Page";
import { Progress, Stat, StatRow } from "../components/Stat";
import { RunStatusBadge } from "../components/Status";
import { StopFailures, StopRun, createStopFailure, stoppable } from "../components/StopRun";
import { LIVE_MS, every, useNav } from "../nav";
import { ago, nowSeconds, plural } from "../text";

const DAY = 24 * 60 * 60;

export function Home() {
  const go = useNav();
  const [runs, { refetch: refetchRuns }] = createResource(() => api.runs(), {
    storage: api.reconcileBy<api.RunSummary[]>("id"),
  });
  const [workflows, { refetch: refetchWorkflows }] = createResource(api.workflows, {
    storage: api.reconcileBy<api.Workflow[]>("name"),
  });
  const [providers] = createResource(api.providers);
  every(LIVE_MS, () => {
    void refetchRuns();
    void refetchWorkflows();
  });

  const all = () => api.loaded(runs) ?? [];
  const saved = () => api.loaded(workflows) ?? [];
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
      title="Home"
      lead="What needs you, what's running, and the workflows you use."
      actions={
        <Button kind="primary" icon="plus" onClick={() => go({ to: "workflow", name: null })}>
          New Workflow
        </Button>
      }
    >
      <StopFailures of={stopFailure} />
      <Show when={api.loaded(providers)?.length === 0}>
        <Card
          icon="connections"
          title="Connect a Provider First"
          detail="Workflows send their steps to models. Connect OpenAI, Anthropic, Ollama or any other platform to start."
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
                      title={run.workflow}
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
                      title={run.workflow}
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
      <Card
        icon="workflows"
        title="Your Workflows"
        actions={
          <Button kind="quiet" icon="next" onClick={() => go({ to: "workflows" })}>
            All Workflows
          </Button>
        }
      >
        <Show when={api.loaded(workflows)}>
          <Show
            when={saved().length > 0}
            fallback={
              <div class="empty">No workflows yet. Make one to chain models and approvals.</div>
            }
          >
            <RowList>
              <For each={saved().slice(0, 5)}>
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
                    detail={workflow.description || plural(workflow.steps.length, "step")}
                    onOpen={() => go({ to: "workflow", name: workflow.name })}
                    trail={
                      <Button
                        icon="play"
                        onClick={() => go({ to: "workflows", launch: workflow.name })}
                      >
                        Run
                      </Button>
                    }
                  />
                )}
              </For>
            </RowList>
          </Show>
        </Show>
      </Card>
      <Show when={runs.error ?? workflows.error}>
        {(error) => <Notice kind="error">{api.failureOf(error()).message}</Notice>}
      </Show>
    </Page>
  );
}
