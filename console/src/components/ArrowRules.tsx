import { For, Show } from "solid-js";
import type { SetStoreFunction } from "solid-js/store";

import type * as api from "../api";
import type { FormFailure } from "../failure";
import { passFocus } from "../focus";
import { RULE_TEXT, type WorkflowDraft, boxName, ruleLabel, textOf, withText } from "../workflow";
import { Button } from "./Button";
import { Card } from "./Card";
import { ChoiceGroup } from "./ChoiceGroup";
import { TextField } from "./Field";

const MEANS: Record<api.RuleKind, string> = {
  always: "Matches every time.",
  model_decides: "The model reads the answer and says if it fits this path.",
  you_decide: "The run stops and asks you.",
  answer_mentions: "Matches when the answer has these words.",
  file_exists: "Matches when the workspace has this file.",
  otherwise: "Matches when no other arrow from this box is taken.",
};

export interface ArrowRulesProps {
  draft: WorkflowDraft;
  setDraft: SetStoreFunction<WorkflowDraft>;
  at: number;
  failure: FormFailure;
  onRemove: () => void;
}

export function ArrowRules(props: ArrowRulesProps) {
  const arrow = () => props.draft.arrows[props.at];
  const name = (id: number | undefined) => {
    const box = props.draft.boxes.find((each) => each.id === id);
    return box ? boxName(box) : "";
  };
  const field = (rule: number, key: string) => `/arrows/${props.at}/rules/${rule}/${key}`;
  const type = (rule: number, text: string) => {
    props.setDraft("arrows", props.at, "rules", rule, (kept) => withText(kept, text));
    const key = RULE_TEXT[arrow()?.rules[rule]?.kind ?? "always"]?.key;
    if (key) props.failure.clearAt(field(rule, key));
  };
  const remove = (rule: number) => {
    const pass = passFocus();
    props.failure.clearInside(`/arrows/${props.at}`);
    props.setDraft("arrows", props.at, "rules", (all) => all.filter((_, at) => at !== rule));
    pass();
  };
  return (
    <Card
      title={`${name(arrow()?.from)} to ${name(arrow()?.to)}`}
      detail="A run takes this arrow when every rule matches."
      actions={
        <Button kind="quiet" icon="trash" label="Remove Arrow" onClick={() => props.onRemove()} />
      }
    >
      <Show when={(arrow()?.rules.length ?? 0) === 0}>
        <p class="field-hint">No rules yet, so a run always takes it.</p>
      </Show>
      <For each={arrow()?.rules ?? []}>
        {(rule, index) => (
          <ChoiceGroup label={ruleLabel(rule.kind)}>
            <div class="row spread">
              <span class="field-label">{ruleLabel(rule.kind)}</span>
              <Button
                kind="quiet"
                icon="trash"
                label="Remove Rule"
                onClick={() => remove(index())}
              />
            </div>
            <Show
              when={RULE_TEXT[rule.kind]}
              fallback={<p class="field-hint">{MEANS[rule.kind]}</p>}
            >
              {(text) => (
                <TextField
                  label={text().label}
                  value={textOf(rule)}
                  hint={MEANS[rule.kind]}
                  error={props.failure.errorAt(field(index(), text().key))}
                  onInput={(typed) => type(index(), typed)}
                />
              )}
            </Show>
          </ChoiceGroup>
        )}
      </For>
    </Card>
  );
}
