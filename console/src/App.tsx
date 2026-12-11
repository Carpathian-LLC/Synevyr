import {
  type Accessor,
  Match,
  type ParentProps,
  type Resource,
  Switch,
  createMemo,
  createResource,
  createSignal,
  untrack,
} from "solid-js";

import * as api from "./api";
import { createChat } from "./chat";
import { CategoryChoices, createCategoryChoices } from "./components/Categories";
import { Sidebar, type SidebarGroup } from "./components/Sidebar";
import { WorkspaceSwitcher } from "./components/WorkspaceSwitcher";
import { LIVE_MS, Nav, Recount, type Route, type Section, every, sectionOf } from "./nav";
import { Access } from "./screens/Access";
import { Agents } from "./screens/Agents";
import { Approvals } from "./screens/Approvals";
import { Chat } from "./screens/Chat";
import { Connections } from "./screens/Connections";
import { Files } from "./screens/Files";
import { Home } from "./screens/Home";
import { IntegrationEditor } from "./screens/IntegrationEditor";
import { Integrations } from "./screens/Integrations";
import { LevelPage } from "./screens/Level";
import { Memories } from "./screens/Memories";
import { NoWorkspace } from "./screens/NoWorkspace";
import { PlaybookEditor } from "./screens/PlaybookEditor";
import { Playbooks } from "./screens/Playbooks";
import { RunView } from "./screens/RunView";
import { Runs } from "./screens/Runs";
import { Settings } from "./screens/Settings";
import { SkillEditor } from "./screens/SkillEditor";
import { Skills } from "./screens/Skills";
import { Toolkit } from "./screens/Toolkit";
import { Tutorial } from "./screens/Tutorial";
import { WorkflowEditor } from "./screens/WorkflowEditor";
import { Workflows } from "./screens/Workflows";
import { WorkspaceChoice, createWorkspaceChoice, createWorkspaceRuns } from "./workspace";

interface Counts {
  waiting: Accessor<number>;
  project: Accessor<number>;
  platform: Accessor<number>;
}

const THIS_WORKSPACE = "This Workspace";

function createSidebarGroups(
  counts: Counts,
  noWorkspace: Accessor<boolean>,
): SidebarGroup<Section>[] {
  return [
    {
      label: THIS_WORKSPACE,
      get off() {
        return noWorkspace();
      },
      items: [
        { key: "home", label: "Overview", icon: "home" },
        { key: "chat", label: "Chat", icon: "chat" },
        { key: "workflows", label: "Workflows", icon: "workflows" },
        { key: "playbooks", label: "Playbooks", icon: "playbooks" },
        { key: "runs", label: "Runs", icon: "runs" },
        {
          key: "approvals",
          label: "Approvals",
          icon: "approvals",
          get count() {
            return counts.waiting();
          },
        },
        { key: "files", label: "Files", icon: "folder" },
        {
          key: "memories",
          label: "Workspace Memories",
          icon: "memories",
          get count() {
            return counts.project();
          },
        },
      ],
    },
    {
      label: "Shared",
      items: [
        { key: "library", label: "Playbook Library", icon: "library" },
        { key: "toolkit", label: "Toolkit", icon: "toolkit" },
        { key: "skills", label: "Skills", icon: "skills" },
        {
          key: "platform-memories",
          label: "Platform Memories",
          icon: "memories",
          get count() {
            return counts.platform();
          },
        },
        { key: "integrations", label: "Integrations", icon: "integrations" },
      ],
    },
    {
      label: "Platform",
      items: [
        { key: "agents", label: "Agents", icon: "agents" },
        { key: "connections", label: "Connections", icon: "connections" },
        { key: "access", label: "Access", icon: "lock" },
        { key: "settings", label: "Settings", icon: "settings" },
        { key: "tutorial", label: "Tutorial", icon: "help" },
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

function Choices(props: ParentProps<{ workspaces: WorkspaceChoice }>) {
  const categories = createCategoryChoices();
  const workspaces = untrack(() => props.workspaces);
  return (
    <CategoryChoices.Provider value={categories}>
      <WorkspaceChoice.Provider value={workspaces}>{props.children}</WorkspaceChoice.Provider>
    </CategoryChoices.Provider>
  );
}

export function App() {
  const [route, setRoute] = createSignal<Route>({ to: "home" });
  const chat = createChat();
  const workspaces = createWorkspaceChoice();
  const [runs, { refetch }] = createWorkspaceRuns(workspaces);
  const [suggestions, { refetch: refetchSuggestions }] = createResource(() =>
    api.memories({ state: "suggested" }),
  );
  const recount = () => {
    void refetch();
    void refetchSuggestions();
  };
  every(LIVE_MS, recount);
  const [content, { refetch: recheckContent }] = createResource(() => api.contentStatus());
  every(LIVE_MS, () => {
    void recheckContent();
  });
  const downloading = () => api.loaded(content)?.state === "downloading";
  const suggestedIn = (workspace: Accessor<number | null | undefined>) =>
    createCount(
      suggestions,
      (listed) => listed.filter((memory) => memory.workspace === workspace()).length,
    );
  const noWorkspace = () => api.loaded(workspaces.listed)?.length === 0;
  const sections = createSidebarGroups(
    {
      waiting: createCount(
        runs,
        (listed) => listed.filter((run) => run.status === "waiting").length,
      ),
      project: suggestedIn(() => workspaces.current()?.id),
      platform: suggestedIn(() => null),
    },
    noWorkspace,
  );
  const needsWorkspace = () =>
    noWorkspace() &&
    sections
      .find((group) => group.label === THIS_WORKSPACE)
      ?.items.some((item) => item.key === sectionOf(route())) === true;

  const at = <K extends Route["to"]>(to: K) => {
    const current = route();
    return current.to === to ? (current as Extract<Route, { to: K }>) : undefined;
  };

  return (
    <Nav.Provider value={setRoute}>
      <Recount.Provider value={recount}>
        <Choices workspaces={workspaces}>
          <div class="shell">
            <Sidebar
              top={<WorkspaceSwitcher />}
              activity={downloading() ? "Downloading content" : undefined}
              groups={sections}
              current={sectionOf(route())}
              onSelect={(to) => setRoute({ to } as Route)}
            />
            <Switch>
              <Match when={needsWorkspace()}>
                <NoWorkspace />
              </Match>
              <Match when={at("home")}>
                <Home />
              </Match>
              <Match when={at("chat")}>
                {(current) => <Chat session={chat} model={current().model} />}
              </Match>
              <Match when={at("approvals")}>
                <Approvals />
              </Match>
              <Match when={at("runs")}>
                <Runs />
              </Match>
              <Match when={at("run")} keyed>
                {(current) => <RunView id={current.id} />}
              </Match>
              <Match when={at("workflows")}>
                <Workflows />
              </Match>
              <Match when={at("workflow")}>
                {(current) => <WorkflowEditor name={current().name} />}
              </Match>
              <Match when={at("files")}>
                <Files />
              </Match>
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
              <Match when={at("tutorial")}>
                <Tutorial />
              </Match>
              <Match when={at("playbooks")}>
                <Playbooks scope="workspace" />
              </Match>
              <Match when={at("library")}>
                <Playbooks scope="library" />
              </Match>
              <Match when={at("playbook")}>
                {(current) => (
                  <PlaybookEditor
                    name={current().name}
                    library={current().library === true}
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
                <Memories scope="project" />
              </Match>
              <Match when={at("platform-memories")}>
                <Memories scope="platform" />
              </Match>
            </Switch>
          </div>
        </Choices>
      </Recount.Provider>
    </Nav.Provider>
  );
}
