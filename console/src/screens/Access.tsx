import { For, Show, createResource, createSignal } from "solid-js";

import * as api from "../api";
import { Button } from "../components/Button";
import { Card, CardList } from "../components/Card";
import { SignInUnderSettings } from "../components/CarpathianAccount";
import { Notice } from "../components/Notice";
import { Page } from "../components/Page";
import { Pill } from "../components/Pill";
import { Revealed } from "../components/Revealed";
import { every, useNav } from "../nav";
import { duration, nowSeconds } from "../text";

const STATUS_WORDS: Record<api.LevelStatus, string> = {
  included: "Included",
  not_requested: "Not Requested",
  pending: "Pending",
  approved: "Approved",
  denied: "Denied",
  ended: "Ended",
};

const STALE =
  "Synevyr couldn't get an answer from Carpathian, so this is the last list it got. Try again later.";

export const staleLine = (access: api.Access, now: number): string => {
  const left = (access.closes_at ?? 0) - now;
  if (left <= 0) return STALE;
  return `Synevyr can't reach Carpathian right now. Your levels stay open for ${duration(left).toLowerCase()} while it keeps trying.`;
};

export const appliable = (level: api.Level) =>
  !level.open && ["not_requested", "denied", "ended"].includes(level.status);

export function LevelStatusPill(props: { level: api.Level }) {
  const kind = () => {
    if (props.level.status === "denied") return "error";
    const held = props.level.status === "approved" || props.level.status === "included";
    return held ? "success" : "neutral";
  };
  return (
    <Pill kind={kind()}>
      {props.level.open ? "Open to Everyone" : STATUS_WORDS[props.level.status]}
    </Pill>
  );
}

export function LevelFacts(props: { level: api.Level }) {
  return (
    <dl class="facts">
      <dt>Opens</dt>
      <dd>
        <Revealed text={props.level.categories.join(", ")} />
      </dd>
      <Show when={props.level.status === "denied" ? props.level.reason : undefined}>
        {(reason) => (
          <>
            <dt>Why it was denied</dt>
            <dd>
              <Revealed text={reason()} />
            </dd>
          </>
        )}
      </Show>
      <Show when={props.level.status === "ended" ? props.level.reason : undefined}>
        {(day) => (
          <>
            <dt>Ended on</dt>
            <dd>{day()}</dd>
          </>
        )}
      </Show>
    </dl>
  );
}

export function Access() {
  const go = useNav();
  const [access] = createResource(api.access);
  const [now, setNow] = createSignal(nowSeconds());
  every(60_000, () => setNow(nowSeconds()));

  return (
    <Page
      title="Access"
      lead="Levels you can ask Carpathian for. Each one unlocks more playbooks and includes the levels below it."
    >
      <SignInUnderSettings />
      <Show when={api.loaded(access)}>
        {(found) => (
          <>
            <Show when={found().stale}>
              <Notice kind="attention">{staleLine(found(), now())}</Notice>
            </Show>
            <CardList>
              <For each={found().levels}>
                {(level) => (
                  <Card
                    icon="lock"
                    title={<Revealed text={level.name} />}
                    detail={<Revealed text={level.description} />}
                    actions={
                      <>
                        <LevelStatusPill level={level} />
                        <Show when={appliable(level)}>
                          <Button kind="primary" onClick={() => go({ to: "level", id: level.id })}>
                            Apply
                          </Button>
                        </Show>
                      </>
                    }
                  >
                    <LevelFacts level={level} />
                  </Card>
                )}
              </For>
            </CardList>
          </>
        )}
      </Show>
      <Show when={access.error}>
        {(error) => (
          <Notice kind="error">
            {api.failureLine("Couldn't load the access levels.", error())}
          </Notice>
        )}
      </Show>
    </Page>
  );
}
