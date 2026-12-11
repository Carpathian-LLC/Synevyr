import type { JSX, ParentProps } from "solid-js";
import { Show, createUniqueId } from "solid-js";

import { Icon, type IconName } from "./Icon";

export interface CardProps extends ParentProps {
  title?: JSX.Element;
  detail?: JSX.Element;
  icon?: IconName;
  logo?: { src: string; name: string };
  actions?: JSX.Element;
  approval?: boolean;
}

export function Card(props: CardProps) {
  return (
    <section
      class="card"
      classList={{
        "step-approval": props.approval === true,
        "card-marked": props.icon !== undefined || props.logo !== undefined,
        "card-logo-marked": props.logo !== undefined,
      }}
    >
      <Show when={props.title !== undefined || props.actions !== undefined}>
        <div class="card-header">
          <div class="card-heading">
            <Show when={props.icon}>{(name) => <Icon name={name()} />}</Show>
            <Show when={props.logo}>
              {(logo) => <img class="card-logo" src={logo().src} alt={logo().name} />}
            </Show>
            <div>
              <h2 class="card-title">{props.title}</h2>
              <Show when={props.detail}>
                <p class="card-detail">{props.detail}</p>
              </Show>
            </div>
          </div>
          <Show when={props.actions}>
            <div class="card-actions">{props.actions}</div>
          </Show>
        </div>
      </Show>
      {props.children}
    </section>
  );
}

export function CardList(props: ParentProps) {
  return <div class="card-list">{props.children}</div>;
}

export interface RowProps extends ParentProps {
  lead?: JSX.Element;
  title?: JSX.Element;
  wrap?: boolean;
  detail?: JSX.Element;
  trail?: JSX.Element;
  onOpen?: () => void;
}

export function Row(props: RowProps) {
  const body = (
    <>
      <Show when={props.lead}>
        <div class="row-lead">{props.lead}</div>
      </Show>
      <div class="row-body">
        <Show when={props.title !== undefined}>
          <div class="row-title" classList={{ "row-title-wrap": props.wrap === true }}>
            {props.title}
          </div>
        </Show>
        <Show when={props.detail}>
          <div class="row-detail">{props.detail}</div>
        </Show>
        {props.children}
      </div>
    </>
  );
  return (
    <div class="list-row">
      <Show when={props.onOpen} fallback={<div class="row-main">{body}</div>}>
        {(open) => (
          <button type="button" class="row-main row-open" onClick={() => open()()}>
            {body}
          </button>
        )}
      </Show>
      <Show when={props.trail}>
        <div class="row-trail">{props.trail}</div>
      </Show>
    </div>
  );
}

export function RowList(props: ParentProps) {
  return <div class="row-list">{props.children}</div>;
}

export interface SettingIds {
  name: string;
  detail: string;
  control: string;
}

export interface SettingRowProps {
  name: string;
  detail?: string;
  control?: (ids: SettingIds) => JSX.Element;
  children?: string;
}

export function SettingRow(props: SettingRowProps) {
  const ids: SettingIds = {
    name: createUniqueId(),
    detail: createUniqueId(),
    control: createUniqueId(),
  };
  return (
    <Row
      title={
        <Show when={props.control} fallback={<span id={ids.name}>{props.name}</span>}>
          <label id={ids.name} class="setting-name" for={ids.control}>
            {props.name}
          </label>
        </Show>
      }
      detail={
        props.detail === undefined ? undefined : (
          <span id={ids.detail} class="setting-detail">
            {props.detail}
          </span>
        )
      }
      trail={props.control?.(ids) ?? props.children}
    />
  );
}
