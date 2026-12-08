import { For, Show } from "solid-js";

import * as api from "../api";
import { keepFocus, moved } from "../focus";
import { Button } from "./Button";
import { ChoiceGroup, withSaved } from "./ChoiceGroup";
import { SwitchField } from "./Field";
import { Pill } from "./Pill";

const GONE = "Synevyr has no skill by this name now. Turn it off to take it off this playbook.";

export interface SkillPickerProps {
  skills: api.Skill[];
  saved: string[];
  chosen: string[];
  errorFor: (name: string) => string | undefined;
  onChange: (chosen: string[]) => void;
}

export function SkillPicker(props: SkillPickerProps) {
  const order = () => [
    ...props.chosen,
    ...withSaved(
      props.skills.map((skill) => skill.name),
      props.saved,
    ).filter((name) => !props.chosen.includes(name)),
  ];
  const listed = (name: string) => props.skills.find((skill) => skill.name === name);
  const change = (chosen: string[]) => {
    const refocus = keepFocus();
    props.onChange(chosen);
    refocus();
  };
  const turn = (name: string, on: boolean) =>
    change(on ? [...props.chosen, name] : props.chosen.filter((kept) => kept !== name));

  return (
    <Show
      when={order().length > 0}
      fallback={<p class="field-hint">No skills yet. Write one on the Skills page.</p>}
    >
      <For each={order()}>
        {(name) => {
          const at = () => props.chosen.indexOf(name);
          return (
            <ChoiceGroup label={name}>
              <SwitchField
                label={name}
                checked={at() !== -1}
                mark={
                  <>
                    <Show when={listed(name) === undefined}>
                      <Pill kind="error">Missing</Pill>
                    </Show>
                    <Show when={at() !== -1 && props.chosen.length > 1}>
                      <div class="row">
                        <Button
                          kind="quiet"
                          icon="up"
                          label="Move up"
                          disabled={at() === 0}
                          onClick={() => change(moved(props.chosen, at(), -1))}
                        />
                        <Button
                          kind="quiet"
                          icon="down"
                          label="Move down"
                          disabled={at() === props.chosen.length - 1}
                          onClick={() => change(moved(props.chosen, at(), 1))}
                        />
                      </div>
                    </Show>
                  </>
                }
                hint={listed(name)?.description || (listed(name) ? undefined : GONE)}
                error={props.errorFor(name)}
                onChange={(on) => turn(name, on)}
              />
            </ChoiceGroup>
          );
        }}
      </For>
    </Show>
  );
}
