import { For, Show, createResource, createSignal } from "solid-js";

import * as api from "../api";
import { Button } from "../components/Button";
import { Card, CardList } from "../components/Card";
import { Notice } from "../components/Notice";
import { Page } from "../components/Page";
import { RemoteConnect } from "../components/RemoteConnect";
import { Revealed } from "../components/Revealed";
import { Tabs } from "../components/Stat";
import { KINDS, lastFailure } from "../integrations";
import { useNav } from "../nav";
import { plural } from "../text";

type Tab = "servers" | "apps";

const TABS: { key: Tab; label: string }[] = [
  { key: "servers", label: "Servers" },
  { key: "apps", label: "Apps" },
];

export function Integrations() {
  const go = useNav();
  const [tab, setTab] = createSignal<Tab>("servers");
  const add = () => go({ to: "integration", name: null });

  return (
    <Page
      title="Integrations"
      lead="Add tools from MCP servers, or turn on apps that work with Synevyr."
      actions={
        <Show when={tab() === "servers"}>
          <Button kind="primary" icon="plus" onClick={add}>
            Add Integration
          </Button>
        </Show>
      }
    >
      <Tabs tabs={TABS} current={tab()} onSelect={setTab} />
      <Show
        when={tab() === "servers"}
        fallback={
          <>
            <RemoteConnect />
            <Card
              icon="connections"
              title="More App Integrations Coming Soon!"
              detail="Other apps will connect here too."
            />
          </>
        }
      >
        <Servers onOpen={(name) => go({ to: "integration", name })} />
      </Show>
    </Page>
  );
}

function Servers(props: { onOpen: (name: string) => void }) {
  const [integrations] = createResource(api.integrations);
  return (
    <>
      <Show when={api.loaded(integrations)}>
        {(list) => (
          <Show
            when={list().length > 0}
            fallback={
              <Card
                icon="integrations"
                title="No integrations yet"
                detail="Connect a program on this machine or a server at an address."
              />
            }
          >
            <CardList>
              <For each={list()}>
                {(integration) => (
                  <IntegrationCard
                    integration={integration}
                    onOpen={() => props.onOpen(integration.name)}
                  />
                )}
              </For>
            </CardList>
          </Show>
        )}
      </Show>
      <Show when={integrations.error}>
        {(error) => (
          <Notice kind="error">
            Couldn't load the integrations. {api.failureOf(error()).message}
          </Notice>
        )}
      </Show>
    </>
  );
}

export function IntegrationFacts(props: { integration: api.Integration }) {
  const kind = () => KINDS[props.integration.kind];
  return (
    <dl class="facts">
      <dt>Kind</dt>
      <dd>{kind().label}</dd>
      <dt>{kind().place}</dt>
      <dd>
        <Revealed text={props.integration.display} />
      </dd>
      <dt>Tools</dt>
      <dd>{plural(props.integration.tools.length, "tool")}</dd>
    </dl>
  );
}

function IntegrationCard(props: { integration: api.Integration; onOpen: () => void }) {
  return (
    <Card
      icon="integrations"
      title={<Revealed text={props.integration.name} />}
      actions={<Button onClick={() => props.onOpen()}>Open</Button>}
    >
      <IntegrationFacts integration={props.integration} />
      <Show when={props.integration.last_error}>
        {(error) => (
          <Notice kind="error">
            <Revealed text={lastFailure(error())} />
          </Notice>
        )}
      </Show>
    </Card>
  );
}
