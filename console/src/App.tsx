import {
  type Accessor,
  Match,
  type Resource,
  Switch,
  createMemo,
  createResource,
  createSignal,
} from "solid-js";

import * as api from "./api";
import { createChat } from "./chat";
import { CategoryChoices, createCategoryChoices } from "./components/Categories";
import { Sidebar, type SidebarGroup } from "./components/Sidebar";
import { LIVE_MS, Nav, Recount, type Route, type Section, every, sectionOf } from "./nav";
import { Access } from "./screens/Access";
import { Agents } from "./screens/Agents";
import { Approvals } from "./screens/Approvals";
import { Chat } from "./screens/Chat";
import { Connections } from "./screens/Connections";
import { Home } from "./screens/Home";
import { IntegrationEditor } from "./screens/IntegrationEditor";
import { Integrations } from "./screens/Integrations";
import { LevelPage } from "./screens/Level";
import { Memories } from "./screens/Memories";
import { PlaybookEditor } from "./screens/PlaybookEditor";
import { Playbooks } from "./screens/Playbooks";
import { RunView } from "./screens/RunView";
import { Runs } from "./screens/Runs";
import { Settings } from "./screens/Settings";
import { SkillEditor } from "./screens/SkillEditor";
import { Skills } from "./screens/Skills";
import { Toolkit } from "./screens/Toolkit";
import { WorkflowEditor } from "./screens/WorkflowEditor";
import { Workflows } from "./screens/Workflows";
import { Workspaces } from "./screens/Workspaces";

function createSidebarGroups(
  waiting: Accessor<number>,
  suggested: Accessor<number>,
): SidebarGroup<Section>[] {
  return [
    {
      label: "Work",
      items: [
        { key: "home", label: "Home", icon: "home" },
        { key: "workspaces", label: "Workspaces", icon: "workspaces" },
        { key: "chat", label: "Chat", icon: "chat" },
        {
          key: "approvals",
          label: "Approvals",
          icon: "approvals",
          get count() {
            return waiting();
          },
        },
        { key: "workflows", label: "Workflows", icon: "workflows" },
        { key: "runs", label: "Runs", icon: "runs" },
      ],
    },
    {
      label: "Library",
      items: [
        { key: "playbooks", label: "Playbooks", icon: "playbooks" },
        { key: "toolkit", label: "Toolkit", icon: "toolkit" },
        { key: "skills", label: "Skills", icon: "skills" },
        {
          key: "memories",
          label: "Memories",
          icon: "memories",
          get count() {
            return suggested();
          },
        },
      ],
    },
    {
      label: "Platform",
      items: [
        { key: "agents", label: "Agents", icon: "agents" },
        { key: "connections", label: "Connections", icon: "connections" },
        { key: "integrations", label: "Integrations", icon: "integrations" },
        { key: "access", label: "Access", icon: "lock" },
        { key: "settings", label: "Settings", icon: "settings" },
      ],
    },
  ];
}

function createCount<T>(listing: Resource<T[]>, counted: (listed: T[]) => number) {
  return createMemo((last: number) => {
    const listed = api.loaded(listing);
    return listed ? counted(listed) : last;
  }, 0);
}

export function App() {
  const [route, setRoute] = createSignal<Route>({ to: "home" });
  const chat = createChat();
  const categoryChoices = createCategoryChoices();
  const [runs, { refetch }] = createResource(() => api.runs());
  const [suggestions, { refetch: refetchSuggestions }] = createResource(() =>
    api.memories({ state: "suggested" }),
  );
  const recount = () => {
    void refetch();
    void refetchSuggestions();
  };
  every(LIVE_MS, recount);
  const waiting = createCount(
    runs,
    (listed) => listed.filter((run) => run.status === "waiting").length,
  );
  const suggested = createCount(suggestions, (listed) => listed.length);
  const sections = createSidebarGroups(waiting, suggested);

  const at = <K extends Route["to"]>(to: K) => {
    const current = route();
    return current.to === to ? (current as Extract<Route, { to: K }>) : undefined;
  };

  return (
    <Nav.Provider value={setRoute}>
      <Recount.Provider value={recount}>
        <CategoryChoices.Provider value={categoryChoices}>
          <div class="shell">
            <Sidebar
              groups={sections}
              current={sectionOf(route())}
              onSelect={(to) => setRoute({ to } as Route)}
            />
            <Switch>
              <Match when={at("home")}>
                <Home />
              </Match>
              <Match when={at("chat")}>
                {(current) => <Chat session={chat} model={current().model} />}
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
              <Match when={at("integrations")}>
                <Integrations />
              </Match>
              <Match when={at("integration")}>
                {(current) => <IntegrationEditor name={current().name} />}
              </Match>
              <Match when={at("access")}>
                <Access />
              </Match>
              <Match when={at("level")}>{(current) => <LevelPage id={current().id} />}</Match>
              <Match when={at("settings")}>
                <Settings />
              </Match>
              <Match when={at("playbooks")}>
                <Playbooks />
              </Match>
              <Match when={at("playbook")}>
                {(current) => (
                  <PlaybookEditor
                    name={current().name}
                    onRenamed={(from, to) => chat.renamePlaybook(from, to)}
                  />
                )}
              </Match>
              <Match when={at("toolkit")}>
                <Toolkit />
              </Match>
              <Match when={at("skills")}>
                <Skills />
              </Match>
              <Match when={at("skill")}>{(current) => <SkillEditor name={current().name} />}</Match>
              <Match when={at("memories")}>
                <Memories />
              </Match>
              <Match when={at("workspaces")}>
                <Workspaces />
              </Match>
            </Switch>
          </div>
        </CategoryChoices.Provider>
      </Recount.Provider>
    </Nav.Provider>
  );
}
