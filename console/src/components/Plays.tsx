import { For, Show, createSignal } from "solid-js";
import type { SetStoreFunction } from "solid-js/store";

import type * as api from "../api";
import type { FormFailure } from "../failure";
import { keepFocus, moved, passFocus } from "../focus";
import { Button } from "./Button";
import { Card } from "./Card";
import { Section } from "./Categories";
import { SelectField, SwitchField, TextField } from "./Field";

export interface PlayDraft {
  plays: api.PlaySpec[];
}

const FIRST_NAME: Partial<Record<api.PlayKind, string>> = {
  approval: "Wait for my OK",
  review: "Review the Run",
};

const PLAY_FIELDS: Record<api.PlayKind, readonly (keyof api.PlaySpec)[]> = {
  model: ["name", "instructions", "automatic"],
  approval: ["name", "automatic"],
  review: ["name", "instructions"],
};

const WHAT: Record<api.PlayKind, string> = {
  model: "The model does this part.",
  approval: "The run stops here until you give your OK. Saying no ends the run.",
  review:
    "A model reads the run so far and suggests changes to this playbook. Each one waits on the Suggestions tab for you to keep or discard.",
};

const REVIEWS: readonly { name: string; look: string }[] = [
  { name: "Review the Run", look: "" },
  {
    name: "Learn From Failures",
    look: "Look at each step that failed and each tool call that failed or was turned down. Say what in the instructions led to it and how they should read instead.",
  },
  {
    name: "Cut Wasted Work",
    look: "Look for tool calls that were repeated or not needed, and steps that redid earlier work. Suggest instructions that get the same result with less work.",
  },
  {
    name: "Check the Result",
    look: "Compare what the run produced with the task it was given and any goal checks. Suggest instructions that close the gap.",
  },
  {
    name: "Sharpen the Plays",
    look: "Look at how the model in each Play read its instructions. Rewrite the instructions of any Play it misread or that left it guessing.",
  },
];

const OWN_REVIEW = "own";

const reviewOf = (look: string) => {
  const at = REVIEWS.findIndex((review) => review.look === look.trim());
  return at === -1 ? OWN_REVIEW : String(at);
};

const REVIEW_CHOICES = [
  ...REVIEWS.map((review, at) => ({ value: String(at), label: review.name })),
  { value: OWN_REVIEW, label: "My Own" },
];

const AUTOMATIC: Partial<Record<api.PlayKind, string>> = {
  model: "Its tool calls run without asking you.",
  approval: "It passes without waiting for you.",
};

export const playFields = (plays: readonly api.PlaySpec[]): string[] =>
  plays.flatMap((play, at) => PLAY_FIELDS[play.kind].map((key) => `/plays/${at}/${key}`));

function blankPlay(kind: api.PlayKind, all: readonly api.PlaySpec[]): api.PlaySpec {
  const first = FIRST_NAME[kind];
  const free = first !== undefined && !all.some((play) => play.name === first);
  return { name: free ? first : `Play ${all.length + 1}`, kind, instructions: "" };
}

export interface PlaysProps {
  draft: PlayDraft;
  setDraft: SetStoreFunction<PlayDraft>;
  failure: FormFailure;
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
          <PlayCard
            play={play}
            number={index() + 1}
            last={index() === props.draft.plays.length - 1}
            errorAt={(key) => props.failure.errorAt(`/plays/${index()}/${key}`)}
            nameFree={(name) => !props.draft.plays.some((other) => other.name === name)}
            onMove={(by) => move(index(), by)}
            onRemove={() => remove(index())}
            onChange={(change) => update(index(), change)}
          />
        )}
      </For>
      <div class="row">
        <Button icon="plus" onClick={() => add("model")}>
          Add a Play
        </Button>
        <Button icon="plus" onClick={() => add("approval")}>
          Add a Wait for My OK
        </Button>
        <Button icon="plus" onClick={() => add("review")}>
          Add a Review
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
  nameFree: (name: string) => boolean;
  onMove: (by: number) => void;
  onRemove: () => void;
  onChange: (change: Partial<api.PlaySpec>) => void;
}

function PlayCard(props: PlayCardProps) {
  const [own, setOwn] = createSignal(false);
  const pickReview = (value: string) => {
    const review = REVIEWS[Number(value)];
    setOwn(value === OWN_REVIEW);
    if (value === OWN_REVIEW || review === undefined) return;
    const named = REVIEWS.some((other) => other.name === props.play.name);
    const rename = named && props.nameFree(review.name);
    props.onChange(
      rename ? { name: review.name, instructions: review.look } : { instructions: review.look },
    );
  };
  return (
    <Card
      approval={props.play.kind === "approval"}
      title={`Play ${props.number}`}
      detail={WHAT[props.play.kind]}
      actions={
        <div class="row">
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
      <Show when={props.play.kind === "review"}>
        <SelectField
          label="Kind of Review"
          value={own() ? OWN_REVIEW : reviewOf(props.play.instructions)}
          choices={REVIEW_CHOICES}
          hint="Each one looks at the run's log for something else. Pick My Own to write your own below."
          onChange={pickReview}
        />
        <TextField
          label="What to Look At"
          multiline
          value={props.play.instructions}
          onInput={(instructions) => props.onChange({ instructions })}
          hint="Optional. Leave it empty and the model looks at the whole run."
          error={props.errorAt("instructions")}
        />
      </Show>
      <Show when={AUTOMATIC[props.play.kind]}>
        {(hint) => (
          <SwitchField
            label="Run Automatically"
            checked={props.play.automatic === true}
            hint={hint()}
            error={props.errorAt("automatic")}
            onChange={(automatic) => props.onChange({ automatic })}
          />
        )}
      </Show>
    </Card>
  );
}
