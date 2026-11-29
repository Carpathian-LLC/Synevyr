import { For, Show } from "solid-js";

interface FieldBase {
  label: string;
  hint?: string;
}

export interface TextFieldProps extends FieldBase {
  value: string;
  onInput: (value: string) => void;
  secret?: boolean;
  placeholder?: string;
  multiline?: boolean;
  onSubmit?: () => void;
}

export function TextField(props: TextFieldProps) {
  const submitOnEnter = (event: KeyboardEvent) => {
    if (props.onSubmit && event.key === "Enter" && !event.shiftKey) {
      event.preventDefault();
      props.onSubmit();
    }
  };
  return (
    <label class="field">
      <span class="field-label">{props.label}</span>
      <Show
        when={props.multiline}
        fallback={
          <input
            class="input"
            type={props.secret ? "password" : "text"}
            value={props.value}
            placeholder={props.placeholder ?? ""}
            autocomplete="off"
            spellcheck={false}
            onInput={(event) => props.onInput(event.currentTarget.value)}
          />
        }
      >
        <textarea
          class="input"
          rows="3"
          value={props.value}
          placeholder={props.placeholder ?? ""}
          onInput={(event) => props.onInput(event.currentTarget.value)}
          onKeyDown={submitOnEnter}
        />
      </Show>
      <Show when={props.hint}>
        <span class="field-hint">{props.hint}</span>
      </Show>
    </label>
  );
}

export interface Choice {
  value: string;
  label: string;
}

export interface SelectFieldProps extends FieldBase {
  value: string;
  choices: Choice[];
  onChange: (value: string) => void;
}

export function SelectField(props: SelectFieldProps) {
  return (
    <label class="field">
      <span class="field-label">{props.label}</span>
      <select
        class="input"
        value={props.value}
        onChange={(event) => props.onChange(event.currentTarget.value)}
      >
        <For each={props.choices}>
          {(choice) => (
            <option value={choice.value} selected={choice.value === props.value}>
              {choice.label}
            </option>
          )}
        </For>
      </select>
      <Show when={props.hint}>
        <span class="field-hint">{props.hint}</span>
      </Show>
    </label>
  );
}
