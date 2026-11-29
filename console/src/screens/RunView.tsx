import { Index, Show, createSignal, onCleanup, onMount, untrack } from "solid-js";

import * as api from "../api";
import { Button } from "../components/Button";
import { Card } from "../components/Card";
import { Decision } from "../components/Decision";
import { Notice } from "../components/Notice";
import { Page } from "../components/Page";
import { Progress } from "../components/Stat";
import { RunStatusBadge, StepStatusBadge, StepStatusMark } from "../components/Status";
import { LIVE_MS, every, useNav } from "../nav";
import { ago, elapsed, nowSeconds, plural } from "../text";

export interface RunViewProps {
  id: number;
}

export function RunView(props: RunViewProps) {
  const go = useNav();
  const [run, setRun] = createSignal<api.Run>();
  const [failure, setFailure] = createSignal<string>();
  const [now, setNow] = createSignal(nowSeconds());
  const [stopping, setStopping] = createSignal(false);
  const request = crypto.randomUUID();
  let watching = false;
  let gone = false;

  const follow = async () => {
    if (watching || gone) return;
    watching = true;
    try {
      setRun(await api.watchRun(request, props.id, setRun));
    } catch (error) {
      const why = api.failureOf(error);
      if (why.code !== api.CANCELLED) setFailure(why.message);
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
  const id = untrack(() => props.id);
  every(LIVE_MS, () => {
    if (untrack(run)?.status !== "waiting") return;
    void api.run(id).then((latest) => {
      setRun(latest);
      if (latest.status === "running") void follow();
    });
  });

  const stop = async () => {
    setStopping(true);
    try {
      setRun(await api.run((await api.cancelRun(props.id)).id));
    } catch (error) {
      setFailure(api.failureOf(error).message);
    } finally {
      setStopping(false);
    }
  };

  const going = () => run()?.status === "running" || run()?.status === "waiting";

  return (
    <Page
      title={run()?.workflow ?? "Run"}
      lead={`Run ${props.id}${run() ? `, started by ${run()?.controller ?? ""}` : ""}`}
      actions={
        <>
          <Button icon="back" onClick={() => go({ to: "runs" })}>
            All Runs
          </Button>
          <Show when={going()}>
            <Button kind="danger" icon="stop" disabled={stopping()} onClick={() => void stop()}>
              Stop Run
            </Button>
          </Show>
        </>
      }
    >
      <Show when={failure()}>{(message) => <Notice kind="error">{message()}</Notice>}</Show>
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
            <Decision run={current()} onDecided={() => void follow()} />
            <Show when={current().finished_at}>
              <Summary run={current()} />
            </Show>
            <Card icon="next" title="Input">
              <pre class="output">{current().input || "No input."}</pre>
            </Card>
            <div class="steps">
              <Index each={current().steps}>
                {(step) => <StepView step={step()} now={now()} />}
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
        {(step) => <pre class="output">{step().output}</pre>}
      </Show>
    </Card>
  );
}

function StepView(props: { step: api.RunStep; now: number }) {
  const [open, setOpen] = createSignal(false);
  const meta = () => {
    const parts: string[] = [];
    if (props.step.kind === "approval") parts.push("Approval");
    const answered = props.step.model ? `${props.step.provider ?? ""}/${props.step.model}` : null;
    const model = answered ?? props.step.requested_model;
    if (props.step.kind === "model") parts.push(model ?? "The only model connected");
    if (props.step.started_at !== null) {
      parts.push(elapsed(props.step.started_at, props.step.finished_at ?? props.now));
    }
    return parts.join(" · ");
  };
  const showOutput = () =>
    props.step.kind === "model" &&
    (props.step.status === "running" || (props.step.status === "done" && open()));

  return (
    <section class="card" classList={{ "step-approval": props.step.kind === "approval" }}>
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
          <Show when={showOutput()}>
            <pre class="output">{props.step.output || "Waiting for the model to write..."}</pre>
          </Show>
        </div>
      </div>
    </section>
  );
}
