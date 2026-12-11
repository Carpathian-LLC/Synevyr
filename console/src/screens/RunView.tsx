import { Index, Show, createResource, createSignal, onCleanup, onMount, untrack } from "solid-js";

import * as api from "../api";
import { Button } from "../components/Button";
import { CallList } from "../components/CallCard";
import { Card } from "../components/Card";
import { Decision } from "../components/Decision";
import { GoalCheck } from "../components/GoalCheck";
import { Notice } from "../components/Notice";
import { Page } from "../components/Page";
import { Revealed } from "../components/Revealed";
import { SendInstruction } from "../components/SendInstruction";
import { Progress } from "../components/Stat";
import { RunStatusBadge, StepStatusBadge, StepStatusMark } from "../components/Status";
import { StopRun, stoppable } from "../components/StopRun";
import { LIVE_MS, every, useNav } from "../nav";
import { ago, elapsed, nowSeconds, plural, writtenSoFar } from "../text";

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
            <SendInstruction run={id} going={going()} />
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
            <div class="steps">
              <Index each={current().steps}>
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
          <pre class="output">
            <Revealed text={step().output} />
          </pre>
        )}
      </Show>
    </Card>
  );
}

interface StepViewProps {
  run: number;
  step: api.RunStep;
  playbookModel: string | null | undefined;
  now: number;
  onDecided: () => Promise<void>;
}

function automaticLine(step: api.RunStep): string {
  if (step.kind === "model") return "Runs automatically";
  return step.status === "done" ? "Passed automatically" : "Passes automatically";
}

function StepView(props: StepViewProps) {
  const go = useNav();
  const [open, setOpen] = createSignal(false);
  const meta = () => {
    const parts: string[] = [];
    if (props.step.kind === "approval") parts.push("Approval");
    if (props.step.automatic) parts.push(automaticLine(props.step));
    if (props.step.playbook) parts.push(`${props.step.playbook} playbook`);
    const answered = props.step.model ? `${props.step.provider ?? ""}/${props.step.model}` : null;
    const model = answered ?? props.step.requested_model ?? props.playbookModel;
    if (props.step.kind === "model" && model !== undefined) {
      parts.push(model ?? "The only model connected");
    }
    if (props.step.started_at !== null) {
      parts.push(elapsed(props.step.started_at, props.step.finished_at ?? props.now));
    }
    return parts.join(" · ");
  };
  const writing = () => props.step.status === "running" || props.step.status === "waiting";
  const written = () => writtenSoFar(props.step.output, writing());
  const showOutput = () => {
    if (props.step.kind !== "model") return false;
    if (props.step.status === "waiting") return written() !== "";
    return props.step.status === "running" || (props.step.status === "done" && open());
  };

  return (
    <Card approval={props.step.kind === "approval"}>
      <div class="step">
        <StepStatusMark status={props.step.status} />
        <div class="step-body">
          <div class="step-head">
            <div>
              <div class="step-name">{props.step.name}</div>
              <div class="step-meta">{meta()}</div>
            </div>
            <div class="row">
              <StepStatusBadge status={props.step.status} />
              <Show when={props.step.run}>
                {(child) => (
                  <Button kind="quiet" onClick={() => go({ to: "run", id: child() })}>
                    Open Run
                  </Button>
                )}
              </Show>
              <Show when={props.step.kind === "model" && props.step.status === "done"}>
                <Button kind="quiet" onClick={() => setOpen(!open())}>
                  {open() ? "Hide Output" : "Show Output"}
                </Button>
              </Show>
            </div>
          </div>
          <Show when={props.step.error}>
            {(message) => <Notice kind="error">{message()}</Notice>}
          </Show>
          <CallList calls={props.step.calls} run={props.run} onDecided={() => props.onDecided()} />
          <Show when={props.step.goal_check}>{(check) => <GoalCheck check={check()} />}</Show>
          <Show when={showOutput()}>
            <pre class="output">
              <Show when={written()} fallback="Waiting for the model to write...">
                <Revealed text={props.step.output} writing={writing()} />
              </Show>
            </pre>
          </Show>
        </div>
      </div>
    </Card>
  );
}
