import { For, Show, createResource } from "solid-js";

import * as api from "../api";
import { Button } from "../components/Button";
import { Card, CardList } from "../components/Card";
import { Notice } from "../components/Notice";
import { Page } from "../components/Page";
import { Revealed } from "../components/Revealed";
import { KINDS, lastFailure } from "../integrations";
import { useNav } from "../nav";
import { plural } from "../text";

export function Integrations() {
  const go = useNav();
  const [integrations] = createResource(api.integrations);
  const add = () => go({ to: "integration", name: null });

  return (
    <Page
      title="Integrations"
      lead="MCP servers you connect. Their tools join the Toolkit and ask you before every call until you change their grade."
      actions={
        <Button kind="primary" icon="plus" onClick={add}>
          Add Integration
        </Button>
      }
    >
      <Show when={api.loaded(integrations)}>
        {(list) => (
          <Show
            when={list().length > 0}
            fallback={
              <Card
                icon="integrations"
                title="No integrations yet"
                detail="Connect a program on this machine or a server at an address, such as your tracker or your files."
                actions={
                  <Button kind="primary" onClick={add}>
                    Add Integration
                  </Button>
                }
              />
            }
          >
            <CardList>
              <For each={list()}>
                {(integration) => (
                  <IntegrationCard
                    integration={integration}
                    onOpen={() => go({ to: "integration", name: integration.name })}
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
    </Page>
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
