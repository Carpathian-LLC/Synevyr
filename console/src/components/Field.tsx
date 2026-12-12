import type { JSX } from "solid-js";
import { For, Show, createEffect, createUniqueId, mergeProps, on, onCleanup } from "solid-js";

import { passFocus } from "../focus";
import { Button } from "./Button";

interface FieldBase {
  label: string;
  hint?: string | undefined;
}

interface InputFieldBase extends FieldBase {
  error?: string | undefined;
}

interface Control {
  id: string;
  noteId: string;
  invalid: () => "true" | undefined;
  describedBy: () => string | undefined;
  bind: (element: HTMLElement) => void;
}

function createControl(props: InputFieldBase, focused?: () => HTMLElement | undefined): Control {
  const id = createUniqueId();
  const noteId = `${id}-note`;
  let element: HTMLElement | undefined;
  createEffect(
    on(
      () => props.error,
      (error) => {
        if (error) (focused?.() ?? element)?.focus();
      },
    ),
  );
  return {
    id,
    noteId,
    invalid: () => (props.error ? "true" : undefined),
    describedBy: () => (props.error || props.hint ? noteId : undefined),
    bind: (bound) => {
      element = bound;
    },
  };
}

function FieldNote(props: { id: string; error: string | undefined; hint: string | undefined }) {
  return (
    <Show
      when={props.error}
      fallback={
        <Show when={props.hint}>
          <span id={props.id} class="field-hint">
            {props.hint}
          </span>
        </Show>
      }
    >
      <span id={props.id} class="field-error">
        {props.error}
      </span>
    </Show>
  );
}

export interface TextFieldProps extends InputFieldBase {
  value: string;
  onInput: (value: string) => void;
  secret?: boolean;
  placeholder?: string;
  multiline?: boolean;
  onSubmit?: () => void;
}

const COMPOSING_KEY_CODE = 229;

function composing(event: KeyboardEvent): boolean {
  return event.isComposing || event.keyCode === COMPOSING_KEY_CODE;
}

export function TextField(props: TextFieldProps) {
  const control = createControl(props);
  const submitOnEnter = (event: KeyboardEvent) => {
    if (props.onSubmit && event.key === "Enter" && !event.shiftKey && !composing(event)) {
      event.preventDefault();
      props.onSubmit();
    }
  };
  return (
    <div class="field">
      <label class="field-label" for={control.id}>
        {props.label}
      </label>
      <Show
        when={props.multiline}
        fallback={
          <input
            ref={control.bind}
            id={control.id}
            class="input"
            type={props.secret ? "password" : "text"}
            value={props.value}
            placeholder={props.placeholder ?? ""}
            autocomplete="off"
            spellcheck={false}
            aria-invalid={control.invalid()}
            aria-describedby={control.describedBy()}
            onInput={(event) => props.onInput(event.currentTarget.value)}
          />
        }
      >
        <textarea
          ref={control.bind}
          id={control.id}
          class="input"
          rows="3"
          value={props.value}
          placeholder={props.placeholder ?? ""}
          aria-invalid={control.invalid()}
          aria-describedby={control.describedBy()}
          onInput={(event) => props.onInput(event.currentTarget.value)}
          onKeyDown={submitOnEnter}
        />
      </Show>
      <FieldNote id={control.noteId} error={props.error} hint={props.hint} />
    </div>
  );
}

export interface SwitchFieldProps extends InputFieldBase {
  checked: boolean | undefined;
  disabled?: boolean;
  mark?: JSX.Element;
  onChange: (checked: boolean) => void;
}

export interface SwitchInputProps {
  id?: string | undefined;
  checked: boolean | undefined;
  disabled?: boolean | undefined;
  invalid?: boolean | undefined;
  label?: string | undefined;
  labelledBy?: string | undefined;
  describedBy?: string | undefined;
  ref?: (element: HTMLInputElement) => void;
  onChange: (checked: boolean) => void;
}

export function SwitchInput(props: SwitchInputProps) {
  return (
    <input
      ref={(element) => props.ref?.(element)}
      id={props.id}
      class="switch"
      classList={{ "switch-unknown": props.checked === undefined }}
      type="checkbox"
      role="switch"
      checked={props.checked ?? false}
      disabled={props.disabled === true || props.checked === undefined}
      aria-invalid={props.invalid === true ? "true" : undefined}
      aria-label={props.label}
      aria-labelledby={props.labelledBy}
      aria-describedby={props.describedBy}
      onChange={(event) => props.onChange(event.currentTarget.checked)}
    />
  );
}

export function SwitchField(props: SwitchFieldProps) {
  const control = createControl(props);
  return (
    <div class="field">
      <div class="field-head">
        <label class="switch-field">
          <SwitchInput
            ref={control.bind}
            checked={props.checked}
            disabled={props.disabled}
            invalid={control.invalid() === "true"}
            describedBy={control.describedBy()}
            onChange={(checked) => props.onChange(checked)}
          />
          <span>{props.label}</span>
        </label>
        {props.mark}
      </div>
      <FieldNote id={control.noteId} error={props.error} hint={props.hint} />
    </div>
  );
}

export interface Choice {
  value: string;
  label: string;
}

export interface SelectFieldProps extends InputFieldBase {
  value: string;
  choices: Choice[];
  mark?: JSX.Element;
  onChange: (value: string) => void;
}

export function SelectField(props: SelectFieldProps) {
  const control = createControl(props);
  return (
    <div class="field">
      <div class="field-head">
        <label class="field-label" for={control.id}>
          {props.label}
        </label>
        {props.mark}
      </div>
      <select
        ref={control.bind}
        id={control.id}
        class="input"
        value={props.value}
        aria-invalid={control.invalid()}
        aria-describedby={control.describedBy()}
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
      <FieldNote id={control.noteId} error={props.error} hint={props.hint} />
    </div>
  );
}

export interface Pair {
  name: string;
  value: string;
}

export interface PairsFieldProps extends InputFieldBase {
  one: string;
  pairs: Pair[];
  secret?: boolean;
  namePlaceholder?: string;
  valuePlaceholder?: string;
  errorFor?: (name: string) => string | undefined;
  onChange: (pairs: Pair[]) => void;
}

const BLANK: Pair = { name: "", value: "" };

export function PairsField(props: PairsFieldProps) {
  const keys = new WeakMap<Pair, number>();
  let made = 0;
  const keyOf = (pair: Pair) => {
    const known = keys.get(pair);
    if (known !== undefined) return known;
    made += 1;
    keys.set(pair, made);
    return made;
  };
  const names = new Map<number, HTMLInputElement>();
  const rowErrors = () => props.pairs.map((pair) => props.errorFor?.(pair.name));
  const wrongAt = () => rowErrors().findIndex((error) => error !== undefined);
  const field = mergeProps(props, {
    get error() {
      return props.error ?? rowErrors().find((error) => error !== undefined);
    },
  });
  const control = createControl(field, () => {
    const pair = props.pairs[Math.max(wrongAt(), 0)];
    return pair && names.get(keyOf(pair));
  });
  const invalid = (name: string) => (props.error || props.errorFor?.(name) ? "true" : undefined);
  const labelId = `${control.id}-label`;
  const changed = (at: number, change: Partial<Pair>) =>
    props.onChange(
      props.pairs.map((pair, index) => {
        if (index !== at) return pair;
        const next = { ...pair, ...change };
        keys.set(next, keyOf(pair));
        return next;
      }),
    );
  const removeLabel = (at: number) => `Remove ${props.one.toLowerCase()} ${at + 1}`;
  const removed = (at: number) => {
    const pass = passFocus(removeLabel(at + 1 < props.pairs.length ? at + 1 : at - 1));
    props.onChange(props.pairs.filter((_, index) => index !== at));
    pass();
  };
  return (
    <div
      class="field"
      role="group"
      aria-labelledby={labelId}
      aria-describedby={control.describedBy()}
    >
      <span id={labelId} class="field-label">
        {props.label}
      </span>
      <For each={props.pairs.map(keyOf)}>
        {(key, at) => {
          const pair = () => props.pairs[at()] ?? BLANK;
          onCleanup(() => names.delete(key));
          return (
            <div class="pair">
              <input
                ref={(element) => names.set(key, element)}
                class="input"
                type="text"
                value={pair().name}
                placeholder={props.namePlaceholder ?? ""}
                autocomplete="off"
                spellcheck={false}
                aria-label={`${props.one} ${at() + 1} name`}
                aria-invalid={invalid(pair().name)}
                onInput={(event) => changed(at(), { name: event.currentTarget.value })}
              />
              <input
                class="input"
                type={props.secret ? "password" : "text"}
                value={pair().value}
                placeholder={props.valuePlaceholder ?? ""}
                autocomplete="off"
                spellcheck={false}
                aria-label={`${props.one} ${at() + 1} value`}
                onInput={(event) => changed(at(), { value: event.currentTarget.value })}
              />
              <Button
                kind="quiet"
                icon="cross"
                label={removeLabel(at())}
                onClick={() => removed(at())}
              />
            </div>
          );
        }}
      </For>
      <div class="row">
        <Button
          icon="plus"
          onClick={() => props.onChange([...props.pairs, { name: "", value: "" }])}
        >
          {`Add ${props.one}`}
        </Button>
      </div>
      <FieldNote id={control.noteId} error={field.error} hint={props.hint} />
    </div>
  );
}
