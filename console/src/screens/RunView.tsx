import {
  Index,
  Show,
  createMemo,
  createResource,
  createSignal,
  onCleanup,
  onMount,
  untrack,
} from "solid-js";

import * as api from "../api";
import { Button } from "../components/Button";
import { Card } from "../components/Card";
import { Decision } from "../components/Decision";
import { Markdown } from "../components/Markdown";
import { Notice } from "../components/Notice";
import { Page } from "../components/Page";
import { Revealed } from "../components/Revealed";
import { RunMap } from "../components/RunMap";
import { SendInstruction } from "../components/SendInstruction";
import { Progress } from "../components/Stat";
import { RunStatusBadge } from "../components/Status";
import { StepView } from "../components/StepView";
import { StopRun, stoppable } from "../components/StopRun";
import { LIVE_MS, every, useNav } from "../nav";
import { type MapNode, liveNode, runMapOf } from "../runmap";
import { ago, elapsed, nowSeconds, plural } from "../text";
import { useWorkspaces } from "../workspace";

export interface RunViewProps {
  id: number;
}

function startedBy(run: api.Run | undefined): string {
  return run ? `, started by ${run.controller}` : "";
}

export function RunView(props: RunViewProps) {
  const go = useNav();
  const [run, setRun] = createSignal<api.Run>();
  const [loadFailed, setLoadFailed] = createSignal<string>();
  const [watchFailed, setWatchFailed] = createSignal<string>();
  const [stopFailed, setStopFailed] = createSignal<string>();
  const [now, setNow] = createSignal(nowSeconds());
  const [playbooks] = createResource(api.playbooks);
  const workspaces = useWorkspaces();
  const [specs] = createResource(
    () => (run()?.workflow ? workspaces?.current()?.id : undefined),
    (workspace) => api.workflows(workspace),
  );
  const [picked, setPicked] = createSignal<number>();
  const request = crypto.randomUUID();
  const id = untrack(() => props.id);
  const trouble = () => loadFailed() ?? watchFailed();
  let watching = false;
  let gone = false;
  let reloading: Promise<void> | undefined;
  let updates = 0;

  const watched = (latest: api.Run) => {
    updates += 1;
    setWatchFailed();
    setRun(latest);
  };
  const follow = async () => {
    if (watching || gone) return;
    watching = true;
    try {
      watched(await api.watchRun(request, id, watched));
    } catch (error) {
      const why = api.failureOf(error);
      if (why.code !== api.CANCELLED) setWatchFailed(why.message);
    } finally {
      watching = false;
    }
  };

  onMount(() => void follow());
  onCleanup(() => {
    gone = true;
    void api.cancel(request);
  });
  every(1000, () => setNow(nowSeconds()));
  const reload = async () => {
    const seen = updates;
    try {
      const latest = await api.run(id);
      setLoadFailed();
      if (updates !== seen) return;
      setRun(latest);
      if (latest.status === "running" || untrack(watchFailed) !== undefined) void follow();
    } catch (error) {
      setLoadFailed(api.failureOf(error).message);
    }
  };
  const refresh = () => {
    const next = (reloading ?? Promise.resolve()).then(reload);
    reloading = next;
    void next.then(() => {
      if (reloading === next) reloading = undefined;
    });
    return next;
  };
  every(LIVE_MS, () => {
    if (reloading !== undefined) return;
    if (untrack(run)?.status === "waiting" || untrack(trouble) !== undefined) void refresh();
  });

  const going = () => {
    const current = run();
    return current !== undefined && stoppable(current.status);
  };
  const playbookModel = (step: api.RunStep) => {
    if (!step.playbook) return null;
    const listed = api.loaded(playbooks);
    return listed ? api.playbookModel(listed, step.playbook) : undefined;
  };

  const map = createMemo(() => {
    const current = run();
    if (!current) return undefined;
    const spec = api.loaded(specs)?.find((one) => one.name === current.workflow);
    return runMapOf(current, spec);
  });
  const chosen = () => {
    const shown = map();
    const key = picked();
    if (!shown) return undefined;
    const found = shown.nodes.find((node) => node.key === key);
    return found ?? shown.nodes.find((node) => node.key === liveNode(shown, run()?.steps ?? []));
  };
  const stepsOf = (node: MapNode) => node.steps.flatMap((at) => run()?.steps[at] ?? []);
  const nodeMeta = (node: MapNode) => {
    const last = stepsOf(node)
      .filter((step) => step.started_at !== null)
      .at(-1);
    if (!last || last.started_at === null) return node.what;
    return `${node.what} · ${elapsed(last.started_at, last.finished_at ?? now())}`;
  };

  const title = () => {
    const current = run();
    return current ? api.runName(current) : "Run";
  };

  return (
    <Page
      title={title()}
      lead={`Run ${props.id}${startedBy(run())}`}
      actions={
        <>
          <Button icon="back" onClick={() => go({ to: "runs" })}>
            All Runs
          </Button>
          <Show when={going()}>
            <StopRun id={id} onStopped={refresh} onFailed={(why) => setStopFailed(why)} />
          </Show>
        </>
      }
    >
      <Show when={trouble()}>
        {(why) => (
          <Notice kind="error">
            {`${run() ? "Couldn't reload the run." : "Couldn't load the run."} ${why()}`}
          </Notice>
        )}
      </Show>
      <Show when={going() && stopFailed()}>
        {(why) => <Notice kind="error">{`Couldn't stop the run. ${why()}`}</Notice>}
      </Show>
      <Show when={run()}>
        {(current) => (
          <>
            <div class="run-header">
              <div class="row spread">
                <div class="row">
                  <RunStatusBadge status={current().status} />
                  <span class="step-meta">
                    {current().finished_at
                      ? `Took ${elapsed(current().started_at, current().finished_at ?? now())}`
                      : `Started ${ago(current().started_at, now()).toLowerCase()}`}
                  </span>
                </div>
              </div>
              <Progress done={current().steps_done} total={current().steps_total} />
            </div>
            <Decision run={current()} onDecided={refresh} />
            <div class="run-layout">
              <div class="run-layout-map">
                <Show when={map()}>
                  {(shown) => (
                    <RunMap
                      label="Where the run is"
                      map={shown()}
                      chosen={chosen()?.key}
                      onChoose={setPicked}
                      meta={nodeMeta}
                    />
                  )}
                </Show>
              </div>
              <div class="run-layout-side">
                <Show when={chosen()}>
                  {(node) => (
                    <Show
                      when={stepsOf(node()).length > 0}
                      fallback={
                        <Card
                          icon="next"
                          title={node().name}
                          detail={
                            current().finished_at
                              ? "This box didn't run."
                              : "This box hasn't started yet."
                          }
                        />
                      }
                    >
                      <div class="steps">
                        <Index each={stepsOf(node())}>
                          {(step) => (
                            <StepView
                              run={id}
                              step={step()}
                              playbookModel={playbookModel(step())}
                              now={now()}
                              onDecided={refresh}
                            />
                          )}
                        </Index>
                      </div>
                    </Show>
                  )}
                </Show>
                <SendInstruction run={id} going={going()} />
              </div>
            </div>
            <Show when={current().finished_at}>
              <Summary run={current()} />
            </Show>
            <Card icon="next" title="Input">
              <pre class="output">
                <Show when={current().input} fallback="No input.">
                  {(input) => <Revealed text={input()} />}
                </Show>
              </pre>
            </Card>
          </>
        )}
      </Show>
    </Page>
  );
}

function Summary(props: { run: api.Run }) {
  const took = () => elapsed(props.run.started_at, props.run.finished_at ?? props.run.started_at);
  const last = () =>
    [...props.run.steps].reverse().find((step) => step.status === "done" && step.output !== "");
  return (
    <Card
      icon={props.run.status === "succeeded" ? "check" : "alert"}
      title={
        props.run.status === "succeeded"
          ? `Finished in ${took()}`
          : props.run.status === "cancelled"
            ? "Stopped before it finished"
            : "This run failed"
      }
      detail={
        props.run.error ??
        `${plural(props.run.steps_done, "step")} done.${
          props.run.status === "succeeded" && last() ? " The last step's output is below." : ""
        }`
      }
    >
      <Show when={props.run.status === "succeeded" && last()}>
        {(step) => (
          <div class="output output-text">
            <Markdown text={step().output} />
          </div>
        )}
      </Show>
    </Card>
  );
}
