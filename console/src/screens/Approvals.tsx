import { For, Show, createEffect, createMemo, createResource, on } from "solid-js";

import * as api from "../api";
import { Button } from "../components/Button";
import { Card } from "../components/Card";
import { Decision } from "../components/Decision";
import { Notice } from "../components/Notice";
import { Page } from "../components/Page";
import { LIVE_MS, every, useNav } from "../nav";
import { ago, nowSeconds } from "../text";

export function Approvals() {
  const [runs, { refetch }] = createResource(() => api.runs());
  every(LIVE_MS, () => void refetch());
  const waitingRuns = () => (api.loaded(runs) ?? []).filter((run) => run.status === "waiting");
  const waiting = () => waitingRuns().map((run) => run.id);
  const stepsDone = (id: number) => waitingRuns().find((run) => run.id === id)?.steps_done ?? 0;

  return (
    <Page
      title="Approvals"
      lead="Runs stopped at an approval step. Nothing goes further until you decide."
    >
      <Show
        when={waiting().length > 0}
        fallback={
          <Card
            icon="approvals"
            title="Nothing to approve"
            detail="When a run reaches an approval step, it waits here for you."
          />
        }
      >
        <div class="card-list">
          <For each={waiting()}>
            {(id) => <Waiting id={id} done={stepsDone(id)} onDecided={() => void refetch()} />}
          </For>
        </div>
      </Show>
      <Show when={runs.error}>
        {(error) => <Notice kind="error">{api.failureOf(error()).message}</Notice>}
      </Show>
    </Page>
  );
}

function Waiting(props: { id: number; done: number; onDecided: () => void }) {
  const go = useNav();
  const [run, { refetch }] = createResource(() => props.id, api.run);
  const done = createMemo(() => props.done);
  createEffect(on(done, () => void refetch(), { defer: true }));
  return (
    <Show when={api.loaded(run)}>
      {(found) => (
        <Card
          icon="clock"
          title={found().workflow}
          detail={`Run ${found().id}, started by ${found().controller} ${ago(found().started_at, nowSeconds()).toLowerCase()}`}
          actions={
            <Button kind="quiet" icon="next" onClick={() => go({ to: "run", id: found().id })}>
              Open Run
            </Button>
          }
        >
          <Decision run={found()} onDecided={() => props.onDecided()} />
        </Card>
      )}
    </Show>
  );
}
