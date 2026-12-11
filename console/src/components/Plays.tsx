import type { JSX } from "solid-js";
import { For, Show } from "solid-js";
import type { SetStoreFunction } from "solid-js/store";

import type * as api from "../api";
import type { FormFailure } from "../failure";
import { keepFocus, moved, passFocus } from "../focus";
import { Button } from "./Button";
import { Card } from "./Card";
import { Section } from "./Categories";
import { SwitchField, TextField } from "./Field";

export interface PlayDraft {
  plays: api.PlaySpec[];
}

const WAIT = "Wait for my OK";

const PLAY_FIELDS: Record<api.PlayKind, readonly (keyof api.PlaySpec)[]> = {
  model: ["name", "instructions", "automatic"],
  approval: ["name", "automatic"],
};

const WHAT: Record<api.PlayKind, string> = {
  model: "The model does this part.",
  approval: "The run stops here until you give your OK. Saying no ends the run.",
};

const AUTOMATIC: Record<api.PlayKind, string> = {
  model: "Its tool calls run without asking you.",
  approval: "It passes without waiting for you.",
};

export const playFields = (plays: readonly api.PlaySpec[]): string[] =>
  plays.flatMap((play, at) => PLAY_FIELDS[play.kind].map((key) => `/plays/${at}/${key}`));

function blankPlay(kind: api.PlayKind, all: readonly api.PlaySpec[]): api.PlaySpec {
  const free = kind === "approval" && !all.some((play) => play.name === WAIT);
  return { name: free ? WAIT : `Play ${all.length + 1}`, kind, instructions: "" };
}

export interface PlaysProps {
  draft: PlayDraft;
  setDraft: SetStoreFunction<PlayDraft>;
  failure: FormFailure;
  canRun: (play: string) => boolean;
  onRun: (play: string) => void;
  below: (play: string) => JSX.Element;
}

export function Plays(props: PlaysProps) {
  const update = (index: number, change: Partial<api.PlaySpec>) => {
    props.setDraft("plays", index, change);
    for (const key of Object.keys(change)) props.failure.clearAt(`/plays/${index}/${key}`);
  };
  const move = (index: number, by: number) => {
    const refocus = keepFocus();
    props.failure.clearInside("/plays");
    props.setDraft("plays", (all) => moved(all, index, by));
    refocus();
  };
  const remove = (index: number) => {
    const pass = passFocus();
    props.failure.clearInside("/plays");
    props.setDraft("plays", (all) => all.filter((_, at) => at !== index));
    pass();
  };
  const add = (kind: api.PlayKind) =>
    props.setDraft("plays", (all) => [...all, blankPlay(kind, all)]);

  return (
    <Section title="Plays">
      <Show when={props.draft.plays.length === 0}>
        <Card title="No Plays yet" detail="Add one below. Plays run from top to bottom." />
      </Show>
      <For each={props.draft.plays}>
        {(play, index) => (
          <>
            <PlayCard
              play={play}
              number={index() + 1}
              last={index() === props.draft.plays.length - 1}
              errorAt={(key) => props.failure.errorAt(`/plays/${index()}/${key}`)}
              canRun={props.canRun(play.name)}
              onRun={() => props.onRun(play.name)}
              onMove={(by) => move(index(), by)}
              onRemove={() => remove(index())}
              onChange={(change) => update(index(), change)}
            />
            {props.below(play.name)}
          </>
        )}
      </For>
      <div class="row">
        <Button icon="plus" onClick={() => add("model")}>
          Add a Play
        </Button>
        <Button icon="plus" onClick={() => add("approval")}>
          Add a Wait for My OK
        </Button>
      </div>
    </Section>
  );
}

interface PlayCardProps {
  play: api.PlaySpec;
  number: number;
  last: boolean;
  errorAt: (key: keyof api.PlaySpec) => string | undefined;
  canRun: boolean;
  onRun: () => void;
  onMove: (by: number) => void;
  onRemove: () => void;
  onChange: (change: Partial<api.PlaySpec>) => void;
}

function PlayCard(props: PlayCardProps) {
  return (
    <Card
      approval={props.play.kind === "approval"}
      title={`Play ${props.number}`}
      detail={WHAT[props.play.kind]}
      actions={
        <div class="row">
          <Show when={props.canRun}>
            <Button icon="play" onClick={() => props.onRun()}>
              Run
            </Button>
          </Show>
          <Button
            kind="quiet"
            icon="up"
            label="Move up"
            disabled={props.number === 1}
            onClick={() => props.onMove(-1)}
          />
          <Button
            kind="quiet"
            icon="down"
            label="Move down"
            disabled={props.last}
            onClick={() => props.onMove(1)}
          />
          <Button kind="quiet" icon="trash" label="Remove Play" onClick={() => props.onRemove()} />
        </div>
      }
    >
      <TextField
        label="Name"
        value={props.play.name}
        onInput={(name) => props.onChange({ name })}
        error={props.errorAt("name")}
      />
      <Show when={props.play.kind === "model"}>
        <TextField
          label="Instructions"
          multiline
          value={props.play.instructions}
          onInput={(instructions) => props.onChange({ instructions })}
          hint="What the model does in this Play. It also follows the playbook's instructions above."
          error={props.errorAt("instructions")}
        />
      </Show>
      <SwitchField
        label="Run Automatically"
        checked={props.play.automatic === true}
        hint={AUTOMATIC[props.play.kind]}
        error={props.errorAt("automatic")}
        onChange={(automatic) => props.onChange({ automatic })}
      />
    </Card>
  );
}
