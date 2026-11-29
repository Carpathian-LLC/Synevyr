import { For, Show, createResource } from "solid-js";

import * as api from "../api";
import { Button } from "../components/Button";
import { Card, CardList } from "../components/Card";
import { Notice } from "../components/Notice";
import { plural } from "../text";

function byProvider(models: api.Model[]): [string, string[]][] {
  const groups = new Map<string, string[]>();
  for (const model of models) {
    groups.set(model.provider, [...(groups.get(model.provider) ?? []), model.id]);
  }
  return [...groups.entries()];
}

export function Models() {
  const [listed, { refetch }] = createResource(api.models);

  return (
    <div class="card-list">
      <div class="row">
        <Button onClick={() => void refetch()}>Refresh</Button>
      </div>
      <Show when={api.loaded(listed)}>
        {(found) => (
          <>
            <For each={found().unreachable}>
              {(failure) => (
                <Notice kind="attention">
                  {failure.provider} could not be reached. {failure.reason}
                </Notice>
              )}
            </For>
            <Show when={found().models.length === 0 && found().unreachable.length === 0}>
              <Card title="No models yet" detail="Connect a provider to see its models here." />
            </Show>
            <CardList>
              <For each={byProvider(found().models)}>
                {([provider, ids]) => (
                  <Card title={provider} detail={plural(ids.length, "model")}>
                    <For each={ids}>{(id) => <div class="mono">{`${provider}/${id}`}</div>}</For>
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
