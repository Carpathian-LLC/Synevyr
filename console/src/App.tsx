import { Match, Switch, createMemo, createResource, createSignal } from "solid-js";

import * as api from "./api";
import { Sidebar, type SidebarGroup } from "./components/Sidebar";
import { LIVE_MS, Nav, type Route, type Section, every, sectionOf } from "./nav";
import { Agents } from "./screens/Agents";
import { Approvals } from "./screens/Approvals";
import { Connections } from "./screens/Connections";
import { Home } from "./screens/Home";
import { RunView } from "./screens/RunView";
import { Runs } from "./screens/Runs";
import { Settings } from "./screens/Settings";
import { WorkflowEditor } from "./screens/WorkflowEditor";
import { Workflows } from "./screens/Workflows";

function groups(waiting: number): SidebarGroup<Section>[] {
  return [
    {
      label: "Work",
      items: [
        { key: "home", label: "Home", icon: "home" },
        { key: "approvals", label: "Approvals", icon: "approvals", count: waiting },
        { key: "workflows", label: "Workflows", icon: "workflows" },
        { key: "runs", label: "Runs", icon: "runs" },
      ],
    },
    {
      label: "Platform",
      items: [
        { key: "agents", label: "Agents", icon: "agents" },
        { key: "connections", label: "Connections", icon: "connections" },
        { key: "settings", label: "Settings", icon: "settings" },
      ],
    },
  ];
}

export function App() {
  const [route, setRoute] = createSignal<Route>({ to: "home" });
  const [runs, { refetch }] = createResource(() => api.runs());
  const [status] = createResource(api.status);
  every(LIVE_MS, () => void refetch());
  const waiting = createMemo(
    () => (api.loaded(runs) ?? []).filter((run) => run.status === "waiting").length,
  );

  const at = <K extends Route["to"]>(to: K) => {
    const current = route();
    return current.to === to ? (current as Extract<Route, { to: K }>) : undefined;
  };

  return (
    <Nav.Provider value={setRoute}>
      <div class="shell">
        <Sidebar
          groups={groups(waiting())}
          current={sectionOf(route())}
          onSelect={(to) => setRoute({ to } as Route)}
          footer={`Synevyr ${api.loaded(status)?.daemon ?? ""}`.trim()}
        />
        <Switch>
          <Match when={at("home")}>
            <Home />
          </Match>
          <Match when={at("approvals")}>
            <Approvals />
          </Match>
          <Match when={at("workflows")}>
            {(current) => <Workflows launch={current().launch} />}
          </Match>
          <Match when={at("workflow")}>
            {(current) => <WorkflowEditor name={current().name} />}
          </Match>
          <Match when={at("runs")}>
            <Runs />
          </Match>
          <Match when={at("run")}>{(current) => <RunView id={current().id} />}</Match>
          <Match when={at("agents")}>
            <Agents />
          </Match>
          <Match when={at("connections")}>
            <Connections />
          </Match>
          <Match when={at("settings")}>
            <Settings />
          </Match>
        </Switch>
      </div>
    </Nav.Provider>
  );
}
