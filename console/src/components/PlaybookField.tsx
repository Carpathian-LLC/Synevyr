import * as api from "../api";
import { SelectField } from "./Field";

export interface PlaybookFieldProps {
  label: string;
  playbooks: api.Playbook[];
  value: string;
  required?: boolean;
  hint?: string | undefined;
  error?: string | undefined;
  onChange: (value: string) => void;
}

const NONE = { value: "", label: "No playbook" };

export function PlaybookField(props: PlaybookFieldProps) {
  const chosen = () => props.playbooks.find((playbook) => playbook.name === props.value);
  const choices = () => [
    ...(props.required ? [] : [NONE]),
    ...props.playbooks.map(({ name }) => ({ value: name, label: name })),
    ...(props.value === "" || chosen() ? [] : [{ value: props.value, label: props.value }]),
  ];
  const hint = () => {
    const found = chosen();
    return found ? found.description || undefined : props.hint;
  };
  return (
    <SelectField
      label={props.label}
      value={props.value}
      choices={choices()}
      hint={hint()}
      error={props.error}
      onChange={(value) => props.onChange(value)}
    />
  );
}
