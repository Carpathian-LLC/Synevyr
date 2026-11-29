import { Show, createResource, onCleanup } from "solid-js";

import * as api from "../api";
import { Card } from "../components/Card";
import { Notice } from "../components/Notice";
import { Page } from "../components/Page";
import { Pill } from "../components/Pill";
import { duration } from "../text";

const REFRESH_MS = 5000;

export function Settings() {
  const [status, { refetch }] = createResource(api.status);
  const [inside] = createResource(api.runsItsOwnDaemon);
  const timer = setInterval(() => void refetch(), REFRESH_MS);
  onCleanup(() => clearInterval(timer));

  return (
    <Page
      title="Settings"
      lead="The background service that routes every request and runs every workflow."
    >
      <Show when={api.loaded(status)}>
        {(found) => (
          <Card
            icon="settings"
            title="Synevyr Service"
            actions={<Pill kind="success">Running</Pill>}
          >
            <dl class="facts">
              <dt>Runs</dt>
              <dd>
                {api.loaded(inside)
                  ? "Inside this app. Closing the window stops it."
                  : "On its own. It keeps running after you close the window."}
              </dd>
              <dt>Version</dt>
              <dd>{found().daemon}</dd>
              <dt>Protocol</dt>
              <dd>
                {found().protocol.major}.{found().protocol.minor}
              </dd>
              <dt>Up for</dt>
              <dd>{duration(found().uptime_seconds)}</dd>
              <dt>Providers</dt>
              <dd>{found().providers}</dd>
            </dl>
          </Card>
        )}
      </Show>
      <Show when={status.error}>
        {(error) => <Notice kind="error">{api.failureOf(error()).message}</Notice>}
      </Show>
    </Page>
  );
}
