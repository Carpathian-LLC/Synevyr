import { Index, Show, createResource } from "solid-js";

import * as api from "../api";
import { Card, Row, RowList } from "../components/Card";
import { Icon } from "../components/Icon";
import { Notice } from "../components/Notice";
import { Page } from "../components/Page";
import { LIVE_MS, every } from "../nav";
import { ago, nowSeconds, plural } from "../text";

interface Controller {
  name: string;
  runs: api.RunSummary[];
}

export function byController(runs: api.RunSummary[]): Controller[] {
  const groups = new Map<string, api.RunSummary[]>();
  for (const run of runs) {
    groups.set(run.controller, [...(groups.get(run.controller) ?? []), run]);
  }
  return [...groups.entries()]
    .map(([name, list]) => ({ name, runs: list }))
    .sort((a, b) => (b.runs[0]?.started_at ?? 0) - (a.runs[0]?.started_at ?? 0));
}

export function Agents() {
  const [runs, { refetch }] = createResource(() => api.runs());
  every(LIVE_MS, () => void refetch());
  const controllers = () => byController(api.loaded(runs) ?? []);

  return (
    <Page
      title="Agents"
      lead="The controllers that start runs: this app and any agent you connect."
    >
      <Card
        icon="agents"
        title="Connect an Agent"
        detail="Any program you run on this machine can start and watch runs over Synevyr's local socket. It names itself when it connects, and that name shows here."
      />
      <Card icon="runs" title="Seen from Recent Runs">
        <Show
          when={controllers().length > 0}
          fallback={
            <Show when={api.loaded(runs)}>
              <div class="empty">No agent has started a run yet.</div>
            </Show>
          }
        >
          <RowList>
            <Index each={controllers()}>
              {(controller) => {
                const waiting = () =>
                  controller().runs.filter((r) => r.status === "waiting").length;
                const failed = () => controller().runs.filter((r) => r.status === "failed").length;
                const active = () => {
                  const latest = controller().runs[0];
                  return latest
                    ? `Active ${ago(latest.started_at, nowSeconds()).toLowerCase()}`
                    : "";
                };
                return (
                  <Row
                    lead={<Icon name="agents" />}
                    title={controller().name}
                    detail={[
                      plural(controller().runs.length, "run"),
                      waiting() > 0 ? `${waiting()} waiting for you` : "",
                      failed() > 0 ? `${failed()} failed` : "",
                    ]
                      .filter((part) => part !== "")
                      .join(" · ")}
                    trail={active()}
                  />
                );
              }}
            </Index>
          </RowList>
        </Show>
      </Card>
      <Show when={runs.error}>
        {(error) => <Notice kind="error">{api.failureOf(error()).message}</Notice>}
      </Show>
    </Page>
  );
}
