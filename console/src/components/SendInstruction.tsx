import { Show, createSignal } from "solid-js";

import * as api from "../api";
import { createFormFailure } from "../failure";
import { Button } from "./Button";
import { Card } from "./Card";
import { TextField } from "./Field";
import { Notice } from "./Notice";
import { Swap } from "./Swap";

const INSTRUCTION = "/instruction";

const HEARD = {
  waiting: "Waiting for the model to read it.",
  read: "The model read your instruction.",
  taken: "Taken back before the model read it.",
};

export interface SendInstructionProps {
  run: number;
  going: boolean;
}

export function SendInstruction(props: SendInstructionProps) {
  const [instruction, setInstruction] = createSignal("");
  const [sending, setSending] = createSignal<string>();
  const [heard, setHeard] = createSignal<keyof typeof HEARD>();
  const failure = createFormFailure(() => (props.going ? [INSTRUCTION] : []));

  const send = async () => {
    if (sending() !== undefined) return;
    const request = crypto.randomUUID();
    const sent = instruction();
    setSending(request);
    setHeard("waiting");
    failure.clear();
    try {
      await api.steerRun(request, props.run, sent);
      if (instruction() === sent) setInstruction("");
      setHeard("read");
    } catch (error) {
      const why = api.failureOf(error);
      setHeard(why.code === api.CANCELLED ? "taken" : undefined);
      if (why.code !== api.CANCELLED) failure.fail(why);
    } finally {
      setSending();
    }
  };
  const takeBack = () => {
    const request = sending();
    if (request !== undefined) void api.cancel(request);
  };

  return (
    <>
      <Show when={props.going}>
        <Card
          icon="chat"
          title="Send an Instruction"
          detail="The model reads it before its next turn. If the run is waiting on you, that's once you decide."
        >
          <TextField
            label="Instruction"
            multiline
            value={instruction()}
            onInput={(value) => {
              setInstruction(value);
              failure.clearAt(INSTRUCTION);
            }}
            onSubmit={() => void send()}
            placeholder="Enter to send, Shift and Enter for a new line"
            error={failure.errorAt(INSTRUCTION)}
          />
          <div class="row">
            <Swap
              when={sending() !== undefined}
              fallback={
                <Button kind="primary" icon="next" onClick={() => void send()}>
                  Send
                </Button>
              }
            >
              <Button kind="secondary" icon="cross" onClick={takeBack}>
                Take Back
              </Button>
            </Swap>
            <Show when={heard()}>
              {(state) => (
                <span class="step-meta" role="status">
                  {HEARD[state()]}
                </span>
              )}
            </Show>
          </div>
        </Card>
      </Show>
      <Show when={failure.banner()}>
        {(why) => <Notice kind="error">{`Couldn't send the instruction. ${why()}`}</Notice>}
      </Show>
    </>
  );
}
