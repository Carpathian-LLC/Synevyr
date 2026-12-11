import { fireEvent, render, screen, within } from "@solidjs/testing-library";

import type * as api from "./api";
import { Sidebar } from "./components/Sidebar";
import { answer, settle } from "./test-daemon";

export { type Handler, answer, callsTo, daemon, resetDaemon, settle } from "./test-daemon";

export function playbook(change: Partial<api.Playbook> = {}): api.Playbook {
  return {
    name: "Writer",
    description: "Turns notes into clear drafts.",
    category: "",
    instructions: "Write plainly. Keep every fact the notes give.",
    skills: [],
    tools: [],
    preauthorized: [],
    model: null,
    plays: [],
    updated_at: 0,
    workspace: null,
    behind: false,
    ...change,
  };
}

export function workspace(change: Partial<api.Workspace> = {}): api.Workspace {
  return {
    id: 1,
    name: "Project",
    description: "",
    folder: "/home/workspaces/1",
    files: 1,
    bytes: 64,
    more: false,
    ...change,
  };
}

export function skill(change: Partial<api.Skill> = {}): api.Skill {
  return {
    name: "Plain language",
    description: "Writes so a busy reader gets the point on the first read.",
    category: "",
    text: "Lead with the point. Keep sentences short.",
    updated_at: 0,
    ...change,
  };
}

export function level(change: Partial<api.Level> = {}): api.Level {
  return {
    id: "defense-team",
    name: "Defense Team",
    description: "Defends and reviews the systems you run.",
    rank: 1,
    open: false,
    categories: ["Defense"],
    status: "not_requested",
    ...change,
  };
}

export const redTeam = (change: Partial<api.Level> = {}) =>
  level({
    id: "red-team",
    name: "Red Team",
    description: "Tests systems you're authorized to attack.",
    rank: 2,
    categories: ["Security Testing"],
    ...change,
  });

export const ladder = (red: Partial<api.Level> = {}, defense: Partial<api.Level> = {}) => [
  level({
    id: "basic",
    name: "Basic",
    description: "Everyday work for everyone.",
    rank: 0,
    open: true,
    categories: ["Research", "Writing", "Data"],
    status: "included",
  }),
  level(defense),
  redTeam(red),
];

export const ACCOUNT = { name: "Ada Lovelace", email: "ada@example.com" };

export const noteOf = (field: HTMLElement) =>
  document.getElementById(field.getAttribute("aria-describedby") ?? "")?.textContent;

export function markedIn(element: Element | null) {
  if (!element) throw new Error("Nothing shows the text");
  const marks = [...element.querySelectorAll(".hidden-char")].map((mark) => mark.textContent);
  return { shown: element.textContent, marks };
}

export const press = async (name: string) => {
  fireEvent.click(screen.getByRole("button", { name }));
  await settle();
};

export const pressFocused = async (button: HTMLElement) => {
  button.focus();
  fireEvent.click(button);
  await settle();
};

export const save = () => press("Save");

export function specsSent(command: string, reply: unknown): unknown[] {
  const sent: unknown[] = [];
  answer(command, (args) => {
    sent.push(args["spec"]);
    return reply;
  });
  return sent;
}

export const playsSent = (sent: unknown[]) =>
  sent.map((spec) => (spec as api.SavePlaybook).plays.map(({ name, kind }) => [name, kind]));

export function refusing(command: string, field: string | undefined, message: string) {
  answer(command, () => {
    throw { code: -32602, message, field };
  });
}

export const type = (label: string, value: string) =>
  fireEvent.input(screen.getByLabelText(label), { target: { value } });

export const title = () => screen.getByRole("heading", { level: 1 }).textContent;

export const cardElement = (name: string) => {
  const card = screen.getByRole("heading", { name }).closest("section");
  if (!card) throw new Error(`No card for ${name}`);
  return card;
};

export const cardOf = (name: string) => within(cardElement(name));

export const groupOf = (name: string) => within(screen.getByRole("group", { name }));

export const sectionsShown = () =>
  screen.queryAllByRole("region").map((region) =>
    within(region)
      .getAllByRole("heading")
      .map((heading) => heading.textContent),
  );

export function settingsDaemon(opensAtLogin: boolean) {
  answer("status", () => ({
    daemon: "0.1.0",
    protocol: { major: 1, minor: 1 },
    uptime_seconds: 5,
    providers: 0,
  }));
  answer("runs_its_own_daemon", () => true);
  answer("opens_at_login", () => opensAtLogin);
  answer("account_status", () => ({ signed_in: false }));
}

export const sidebarFooter = () =>
  screen.getByText((_, element) => element?.textContent === "by Carpathian AI");

export const makerLink = () => screen.getByRole("link", { name: "Carpathian AI" });

export const renderSidebar = (activity?: string) =>
  render(() => (
    <Sidebar
      activity={activity}
      groups={[{ label: "Work", items: [{ key: "home", label: "Home", icon: "home", count: 3 }] }]}
      current="home"
      onSelect={() => undefined}
    />
  ));

export function step(change: Partial<api.RunStep>): api.RunStep {
  return {
    name: "Draft",
    kind: "model",
    requested_model: null,
    status: "done",
    provider: "local",
    model: "m",
    output: "First draft",
    error: null,
    started_at: 0,
    finished_at: 1,
    calls: [],
    ...change,
  };
}

export const ADDRESS = "https://example.com/reports/2026/q4?page=2";

export function toolCall(change: Partial<api.ToolCall>): api.ToolCall {
  return {
    id: "c-1-0-0",
    tool: "web.fetch",
    grade: "G2",
    arguments: { url: ADDRESS },
    status: "waiting",
    result: null,
    ...change,
  };
}

export function fullRun(change: Partial<api.Run>): api.Run {
  return {
    id: 7,
    playbook: "Review",
    controller: "synevyr-app/0.1.0",
    status: "running",
    steps_done: 1,
    steps_total: 2,
    error: null,
    started_at: 0,
    finished_at: null,
    input: "Contract",
    steps: [step({}), step({ name: "Check", status: "running", output: "" })],
    ...change,
  };
}

export const waitingRun = () =>
  fullRun({
    status: "waiting",
    steps: [step({}), step({ name: "Approve", kind: "approval", status: "waiting", output: "" })],
  });
