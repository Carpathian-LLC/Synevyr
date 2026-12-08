import { Show } from "solid-js";

import * as api from "../api";
import { type Choice, SelectField } from "./Field";
import { Pill } from "./Pill";

export interface ModelFieldProps {
  models: api.Model[];
  value: string;
  first?: Choice;
  error?: string | undefined;
  onChange: (value: string) => void;
}

const NO_TOOLS = "This model can't call tools, so it answers from what it knows.";

export function ModelField(props: ModelFieldProps) {
  const chosen = () => props.models.find((model) => api.modelName(model) === props.value);
  const choices = () => [
    ...(props.first ? [props.first] : []),
    ...props.models.map((model) => ({
      value: api.modelName(model),
      label: model.no_tools ? `${api.modelName(model)} · No tools` : api.modelName(model),
    })),
    ...(props.value === "" || props.value === props.first?.value || chosen()
      ? []
      : [{ value: props.value, label: props.value }]),
  ];
  return (
    <SelectField
      label="Model"
      value={props.value}
      choices={choices()}
      mark={
        <Show when={chosen()?.no_tools}>
          <Pill>No tools</Pill>
        </Show>
      }
      hint={chosen()?.no_tools ? NO_TOOLS : undefined}
      error={props.error}
      onChange={(value) => props.onChange(value)}
    />
  );
}
