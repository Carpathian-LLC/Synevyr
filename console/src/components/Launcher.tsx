import { For, Show, createSignal, untrack } from "solid-js";

import * as api from "../api";
import { createFormFailure } from "../failure";
import { useNav } from "../nav";
import { useWorkspaces } from "../workspace";
import { Button } from "./Button";
import { Card } from "./Card";
import { ChoiceGroup } from "./ChoiceGroup";
import { SwitchField, TextField } from "./Field";
import { Notice } from "./Notice";

const INPUT = "/input";
const TURNS = "/max_turns";
const TURNS_WANTED = `Enter a whole number from 1 to ${api.MAX_TURNS}, or leave it blank.`;
const NONSTOP = "Run Without Stopping";

function turnsFrom(text: string): number | null | undefined {
  const given = text.trim();
  if (given === "") return null;
  const turns = Number(given);
  return /^\d+$/.test(given) && turns >= 1 && turns <= api.MAX_TURNS ? turns : undefined;
}

export interface Automatic {
  plays: string[];
  all: boolean;
}

export type StartRun = (
  input: string,
  maxTurns: number | null,
  workspace: number | null,
  automatic: Automatic,
) => Promise<api.RunSummary>;

export interface LauncherProps {
  title: string;
  detail: string;
  plays?: readonly api.PlaySpec[];
  nonstop?: string;
  start: StartRun;
  onClose: () => void;
}

const saved = (play: api.PlaySpec) => play.automatic === true;
const names = (plays: readonly api.PlaySpec[]) => plays.map((play) => play.name);

export function Launcher(props: LauncherProps) {
  const go = useNav();
  const workspaces = useWorkspaces();
  const [input, setInput] = createSignal("");
  const [turns, setTurns] = createSignal("");
  const [busy, setBusy] = createSignal(false);
  const plays = () => props.plays ?? [];
  const [chosen, setChosen] = createSignal(untrack(() => names(plays().filter(saved))));
  const [all, setAll] = createSignal(false);
  const failure = createFormFailure(() => [INPUT, TURNS]);

  const isOn = (play: api.PlaySpec) => saved(play) || chosen().includes(play.name);
  const everything = () => (props.plays ? plays().every(isOn) : all());
  const runEverything = (on: boolean) => {
    setAll(on);
    setChosen(names(on ? plays() : plays().filter(saved)));
  };
  const choose = (name: string, on: boolean) =>
    setChosen((was) => (on ? [...was, name] : was.filter((kept) => kept !== name)));

  const start = async () => {
    if (busy()) return;
    const maxTurns = turnsFrom(turns());
    if (maxTurns === undefined) {
      failure.fail({ message: TURNS_WANTED, field: TURNS });
      return;
    }
    setBusy(true);
    try {
      const workspace = workspaces?.current()?.id ?? null;
      const automatic = { plays: names(plays().filter(isOn)), all: everything() };
      const run = await props.start(input(), maxTurns, workspace, automatic);
      go({ to: "run", id: run.id });
    } catch (error) {
      failure.fail(error);
      setBusy(false);
    }
  };

  return (
    <Card
      icon="play"
      title={props.title}
      detail={props.detail}
      actions={<Button kind="quiet" icon="cross" label="Close" onClick={() => props.onClose()} />}
    >
      <TextField
        label="Input"
        multiline
        value={input()}
        onInput={(value) => {
          setInput(value);
          failure.clearAt(INPUT);
        }}
        onSubmit={() => void start()}
        placeholder="Enter to start, Shift and Enter for a new line"
        error={failure.errorAt(INPUT)}
      />
      <TextField
        label="Turns per step"
        value={turns()}
        onInput={(value) => {
          setTurns(value);
          failure.clearAt(TURNS);
        }}
        hint={`Leave it blank and each step answers once. Give a number from 1 to ${api.MAX_TURNS} and each step works toward its goal for up to that many turns, until the model reports the goal met.`}
        error={failure.errorAt(TURNS)}
      />
      <Show
        when={plays().length !== 1}
        fallback={<AutomaticPlays plays={plays()} on={isOn} choose={choose} />}
      >
        <ChoiceGroup
          label={NONSTOP}
          more={
            plays().length > 0 ? (
              <AutomaticPlays plays={plays()} on={isOn} choose={choose} />
            ) : undefined
          }
        >
          <SwitchField
            label={NONSTOP}
            checked={everything()}
            hint={props.nonstop ?? "Every Play runs automatically."}
            onChange={runEverything}
          />
        </ChoiceGroup>
      </Show>
      <div class="row">
        <Button kind="primary" icon="play" disabled={busy()} onClick={() => void start()}>
          Start Run
        </Button>
      </div>
      <Show when={failure.banner()}>{(message) => <Notice kind="error">{message()}</Notice>}</Show>
    </Card>
  );
}

interface AutomaticPlaysProps {
  plays: readonly api.PlaySpec[];
  on: (play: api.PlaySpec) => boolean;
  choose: (name: string, on: boolean) => void;
}

function AutomaticPlays(props: AutomaticPlaysProps) {
  return (
    <For each={props.plays}>
      {(play) => (
        <SwitchField
          label={`Run ${play.name} Automatically`}
          checked={props.on(play)}
          disabled={saved(play)}
          hint={saved(play) ? "Saved to run automatically." : undefined}
          onChange={(on) => props.choose(play.name, on)}
        />
      )}
    </For>
  );
}
