import { For, createSignal } from "solid-js";

import * as api from "../api";
import { passFocus } from "../focus";
import { useRecount } from "../nav";
import { Button } from "./Button";
import { Notice } from "./Notice";

export const stoppable = (status: api.RunStatus) => status === "running" || status === "waiting";

export interface StopRunProps {
  id: number;
  onStopped: () => unknown;
  onFailed: (why: string | undefined) => void;
}

export function StopRun(props: StopRunProps) {
  const recount = useRecount();
  const [stopping, setStopping] = createSignal(false);

  const stop = async () => {
    const pass = passFocus();
    setStopping(true);
    props.onFailed(undefined);
    try {
      await api.cancelRun(props.id);
      recount();
      await props.onStopped();
    } catch (error) {
      props.onFailed(api.failureOf(error).message);
    } finally {
      setStopping(false);
    }
    pass();
  };

  return (
    <Button kind="danger" icon="stop" disabled={stopping()} onClick={() => void stop()}>
      Stop Run
    </Button>
  );
}

export interface StopFailure {
  messages: () => string[];
  onFailed: (id: number) => (why: string | undefined) => void;
}

export function createStopFailure(runs: () => readonly api.RunSummary[]): StopFailure {
  const [failed, setFailed] = createSignal<readonly { id: number; why: string }[]>([]);
  const messages = () =>
    failed()
      .filter(({ id }) => runs().some((run) => run.id === id && stoppable(run.status)))
      .map(({ id, why }) => `Couldn't stop run ${id}. ${why}`);
  const onFailed = (id: number) => (why: string | undefined) =>
    setFailed((all) => [
      ...all.filter((kept) => kept.id !== id),
      ...(why === undefined ? [] : [{ id, why }]),
    ]);
  return { messages, onFailed };
}

export function StopFailures(props: { of: StopFailure }) {
  return (
    <For each={props.of.messages()}>{(message) => <Notice kind="error">{message}</Notice>}</For>
  );
}
