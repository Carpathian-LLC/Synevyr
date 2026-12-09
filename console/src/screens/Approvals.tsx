import { For, Show, createEffect, createMemo, createResource, on } from "solid-js";

import * as api from "../api";
import { Button } from "../components/Button";
import { CallList } from "../components/CallCard";
import { Card, CardList } from "../components/Card";
import { Decision, awaiting } from "../components/Decision";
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
      lead="Runs stopped at an approval step or at a tool call that asks first. Nothing goes further until you decide."
    >
      <Show
        when={waiting().length > 0}
        fallback={
          <Card
            icon="approvals"
            title="Nothing to approve"
            detail="When a run reaches an approval step or a tool call that asks first, it waits here for you."
          />
        }
      >
        <CardList>
          <For each={waiting()}>
            {(id) => (
              <Waiting id={id} done={stepsDone(id)} onDecided={() => api.refreshed(refetch)} />
            )}
          </For>
        </CardList>
      </Show>
      <Show when={runs.error}>
        {(error) => <Notice kind="error">{api.failureOf(error()).message}</Notice>}
      </Show>
    </Page>
  );
}

const waitingCalls = (run: api.Run) =>
  run.steps.flatMap((step) => step.calls).filter((call) => call.status === "waiting");

function Waiting(props: { id: number; done: number; onDecided: () => Promise<void> }) {
  const go = useNav();
  const [run, { refetch }] = createResource(() => props.id, api.run);
  const done = createMemo(() => props.done);
  createEffect(on(done, () => void refetch(), { defer: true }));
  every(LIVE_MS, () => {
    const shown = api.loaded(run);
    if (shown && !awaiting(shown)) void refetch();
  });
  const decided = () => Promise.all([api.refreshed(refetch), props.onDecided()]);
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
          <CallList calls={waitingCalls(found())} run={found().id} onDecided={decided} />
        </Card>
      )}
    </Show>
  );
}
