import { For, Show, createResource } from "solid-js";

import * as api from "../api";
import { Button } from "../components/Button";
import { Card, CardList, Row, RowList } from "../components/Card";
import { Notice, Unreachable } from "../components/Notice";
import { Pill } from "../components/Pill";
import { useNav } from "../nav";
import { plural } from "../text";

function byProvider(models: api.Model[]): [string, api.Model[]][] {
  const groups = new Map<string, api.Model[]>();
  for (const model of models) {
    groups.set(model.provider, [...(groups.get(model.provider) ?? []), model]);
  }
  return [...groups.entries()];
}

export function Models() {
  const go = useNav();
  const [listed, { refetch }] = createResource(api.models);

  return (
    <div class="card-list">
      <div class="row">
        <Button onClick={() => void refetch()}>Refresh</Button>
      </div>
      <Show when={api.loaded(listed)}>
        {(found) => (
          <>
            <Unreachable providers={found().unreachable} />
            <Show when={found().models.length === 0 && found().unreachable.length === 0}>
              <Card title="No models yet" detail="Connect a provider to see its models here." />
            </Show>
            <CardList>
              <For each={byProvider(found().models)}>
                {([provider, listed]) => (
                  <Card title={provider} detail={plural(listed.length, "model")}>
                    <RowList>
                      <For each={listed}>
                        {(model) => {
                          const name = api.modelName(model);
                          return (
                            <Row
                              title={name}
                              trail={
                                <>
                                  <Show when={model.no_tools}>
                                    <Pill>No tools</Pill>
                                  </Show>
                                  <Button
                                    kind="quiet"
                                    icon="chat"
                                    label={`Chat with ${name}`}
                                    onClick={() => go({ to: "chat", model: name })}
                                  >
                                    Chat
                                  </Button>
                                </>
                              }
                            />
                          );
                        }}
                      </For>
                    </RowList>
                  </Card>
                )}
              </For>
            </CardList>
          </>
        )}
      </Show>
      <Show when={listed.error}>
        {(error) => <Notice kind="error">{api.failureOf(error()).message}</Notice>}
      </Show>
    </div>
  );
}
