import { Show, createMemo, createResource, createSignal } from "solid-js";

import * as api from "../api";
import { inWorkspace } from "../workspace";
import { SelectField } from "./Field";
import { Launcher } from "./Launcher";
import { PlaybookLauncher } from "./PlaybookLauncher";
import { Tabs } from "./Stat";
import { WorkflowLauncher } from "./WorkflowLauncher";

const WORKFLOW = "workflow:";
const PLAYBOOK = "playbook:";
const EVERY_PLAY = { value: "", label: "Every Play" };

export interface NewRunProps {
  workspace: number;
  onClose: () => void;
}

export function NewRun(props: NewRunProps) {
  const [playbooks] = createResource(api.playbooks);
  const [workflows] = createResource(
    () => props.workspace,
    (id) => api.workflows(id),
  );
  const [picked, setPicked] = createSignal("");
  const [play, setPlay] = createSignal("");

  const own = () => inWorkspace(api.loaded(playbooks), props.workspace);
  const choices = () => [
    ...(api.loaded(workflows) ?? []).map((workflow) => ({
      key: `${WORKFLOW}${workflow.name}`,
      label: workflow.name,
    })),
    ...own().map((playbook) => ({ key: `${PLAYBOOK}${playbook.name}`, label: playbook.name })),
  ];
  const workflow = () =>
    (api.loaded(workflows) ?? []).find((one) => `${WORKFLOW}${one.name}` === picked());
  const playbook = () => own().find((one) => `${PLAYBOOK}${one.name}` === picked());
  const launch = createMemo(() => {
    const chosen = playbook();
    return chosen ? { playbook: chosen, play: play() === "" ? null : play() } : undefined;
  });
  const pick = (value: string) => {
    setPicked(value);
    setPlay("");
  };

  return (
    <Launcher
      title="New Run"
      detail="Pick a workflow or a playbook from this workspace."
      onClose={props.onClose}
    >
      <Show when={api.loaded(workflows) && api.loaded(playbooks)}>
        <Show
          when={choices().length > 0}
          fallback={<p class="field-hint">Nothing to run in this workspace yet.</p>}
        >
          <Tabs kind="chips" tabs={choices()} current={picked()} onSelect={pick} />
        </Show>
      </Show>
      <Show when={(playbook()?.plays.length ?? 0) > 1 ? playbook() : undefined}>
        {(chosen) => (
          <SelectField
            label="Plays"
            value={play()}
            choices={[
              EVERY_PLAY,
              ...chosen().plays.map((one) => ({ value: one.name, label: one.name })),
            ]}
            onChange={setPlay}
          />
        )}
      </Show>
      <Show when={workflow()} keyed>
        {(spec) => <WorkflowLauncher workspace={props.workspace} workflow={spec} />}
      </Show>
      <Show when={launch()} keyed>
        {(run) => <PlaybookLauncher playbook={run.playbook} play={run.play} />}
      </Show>
    </Launcher>
  );
}
