import { For, Show, createResource } from "solid-js";

import * as api from "../api";
import { Button } from "../components/Button";
import { Card, CardList } from "../components/Card";
import { SignInUnderSettings } from "../components/CarpathianAccount";
import { Notice } from "../components/Notice";
import { Page } from "../components/Page";
import { Pill } from "../components/Pill";
import { Revealed } from "../components/Revealed";
import { useNav } from "../nav";

const STATUS_WORDS: Record<api.LevelStatus, string> = {
  included: "Included",
  not_requested: "Not Requested",
  pending: "Pending",
  approved: "Approved",
  denied: "Denied",
};

const STALE =
  "Synevyr couldn't reach Carpathian, so this is the last answer it had. Playbooks that need a level stay locked until Carpathian answers again.";

export const appliable = (level: api.Level) =>
  !level.open && (level.status === "not_requested" || level.status === "denied");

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
    </dl>
  );
}

export function Access() {
  const go = useNav();
  const [access] = createResource(api.access);

  return (
    <Page
      title="Access"
      lead="Carpathian's access levels. Each one opens the playbooks in its categories and includes every level below it."
    >
      <SignInUnderSettings />
      <Show when={api.loaded(access)}>
        {(found) => (
          <>
            <Show when={found().stale}>
              <Notice kind="attention">{STALE}</Notice>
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
            Couldn't load the access levels. {api.failureOf(error()).message}
          </Notice>
        )}
      </Show>
    </Page>
  );
}
