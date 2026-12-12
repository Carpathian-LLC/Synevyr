import { For } from "solid-js";

import { Button } from "../components/Button";
import { Card, CardList } from "../components/Card";
import type { IconName } from "../components/Icon";
import { Page } from "../components/Page";
import { type Section, useNav } from "../nav";

interface Part {
  icon: IconName;
  name: string;
  what: string;
  page: Section;
}

const PARTS: Part[] = [
  {
    icon: "workspaces",
    name: "Workspaces",
    page: "home",
    what: "One project. Its chats, files, playbooks and memories stay together. Switch workspaces at the top of the sidebar.",
  },
  {
    icon: "chat",
    name: "Chat",
    page: "chat",
    what: "Talk with a model. It can read and write files in the workspace you're in.",
  },
  {
    icon: "playbooks",
    name: "Playbooks",
    page: "playbooks",
    what: "Steps for one kind of job, like Port Testing. Run one step or all of them.",
  },
  {
    icon: "play",
    name: "Plays",
    page: "playbooks",
    what: "One step in a playbook. A Play asks a model to do something, or waits for your OK. You choose whether each one runs on its own.",
  },
  {
    icon: "workflows",
    name: "Workflows",
    page: "workflows",
    what: "Playbooks joined by arrows, so one leads to the next. Rules on an arrow pick which way to go.",
  },
  {
    icon: "runs",
    name: "Runs",
    page: "runs",
    what: "Each time a playbook or workflow runs. Open one to see what happened.",
  },
  {
    icon: "approvals",
    name: "Approvals",
    page: "approvals",
    what: "Work that's waiting for your OK.",
  },
  {
    icon: "folder",
    name: "Files",
    page: "files",
    what: "The workspace's folder. Open, edit, add and delete files here.",
  },
  {
    icon: "memories",
    name: "Memories",
    page: "memories",
    what: "Facts models read before they answer. Workspace memories stay in one workspace. Platform memories reach every workspace.",
  },
  {
    icon: "library",
    name: "Playbook Library",
    page: "library",
    what: "Playbooks you keep for every workspace. Add one to a workspace to use it there.",
  },
  {
    icon: "skills",
    name: "Skills",
    page: "skills",
    what: "Know-how a model reads while it works, like Proofreading. Models pick the skills they need.",
  },
  {
    icon: "toolkit",
    name: "Toolkit",
    page: "toolkit",
    what: "What models can do while they work, like read a web page or run code.",
  },
  {
    icon: "integrations",
    name: "Integrations",
    page: "integrations",
    what: "Tools from other programs, and apps that work with Synevyr.",
  },
  {
    icon: "agents",
    name: "Agents",
    page: "agents",
    what: "Apps and agents that can start runs.",
  },
  {
    icon: "connections",
    name: "Connections",
    page: "connections",
    what: "The AI services you use, like OpenAI or Anthropic.",
  },
  {
    icon: "lock",
    name: "Access",
    page: "access",
    what: "Ask Carpathian for more playbooks, like Defense or Red Team.",
  },
  {
    icon: "settings",
    name: "Settings",
    page: "settings",
    what: "How Synevyr runs on this computer, and its logs.",
  },
];

export function Tutorial() {
  const go = useNav();
  return (
    <Page title="Tutorial" lead="What each part of Synevyr is for.">
      <CardList>
        <For each={PARTS}>
          {(part) => (
            <Card
              icon={part.icon}
              title={part.name}
              detail={part.what}
              actions={
                <Button label={`Open ${part.name}`} onClick={() => go({ to: part.page })}>
                  Open
                </Button>
              }
            />
          )}
        </For>
      </CardList>
    </Page>
  );
}
