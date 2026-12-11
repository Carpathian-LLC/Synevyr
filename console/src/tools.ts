import * as api from "./api";

const PLAIN: Record<string, string> = {
  "code.run":
    "Runs Python the model writes inside its workspace, with no network and a time limit.",
  "command.run":
    "Runs a program on this computer, such as nmap or curl, in the workspace. It can reach the network.",
  "workspace.list": "Lists the files in the model's workspace.",
  "workspace.read": "Reads a file in the model's workspace.",
  "workspace.write":
    "Writes a file in the model's workspace. Nothing outside the workspace changes.",
  "math.calculate": "Works out arithmetic, so the sums in an answer come out right.",
  "memory.search": "Searches the facts you kept for this playbook, older ones included.",
  "memory.suggest":
    "Suggests a fact for this playbook to remember. It waits in Memories until you keep it.",
  "runs.read_output": "Reads what a playbook run produced, step by step.",
  "time.now": "Tells the model today's date and the time.",
  "web.fetch": "Reads a web page at an address the model picks.",
};

export function plainLine(tool: api.Tool): string {
  const own = tool.description.trim();
  const end = own.search(/[.!?](\s|$)/);
  return PLAIN[tool.name] ?? (end === -1 ? own : own.slice(0, end + 1));
}

const GRADE_WORDS: Record<api.Grade, string> = {
  G0: "Only reads, never asks",
  G1: "Changes this computer, can be undone, never asks",
  G2: "Reaches outside this computer, asks first",
  G3: "Can't be undone, asks first",
};

export const gradeLabel = (grade: api.Grade) => `${grade} · ${GRADE_WORDS[grade]}`;

export const gradesFrom = (floor: api.Grade) => api.GRADES.slice(api.GRADES.indexOf(floor));

export const NEW_PLAYBOOK_TOOLS = ["command.run"];

export const AUTO = "auto";
export const AUTO_LABEL = "Auto · Never asks";

const AUTO_WARNINGS: Partial<Record<api.Grade, string>> = {
  G2: "It reaches outside this computer",
  G3: "What it does can't be undone",
};

export const autoWarning = (grade: api.Grade) => AUTO_WARNINGS[grade];

const LABELS: Record<string, string> = { url: "Address" };

function labelOf(key: string): string {
  const words = key.split("_").join(" ");
  return LABELS[key] ?? words.charAt(0).toUpperCase() + words.slice(1);
}

const readable = (value: unknown) =>
  typeof value === "string" ? value : (JSON.stringify(value) ?? String(value));

export interface Fact {
  label: string;
  value: string;
}

export function argumentsOf(given: unknown): Fact[] {
  if (given === null || given === undefined) return [];
  if (typeof given !== "object" || Array.isArray(given)) {
    return [{ label: "Arguments", value: readable(given) }];
  }
  return Object.entries(given).map(([key, value]) => ({
    label: labelOf(key),
    value: readable(value),
  }));
}

export const isGoalReport = (call: api.ToolCall) =>
  call.tool === api.GOAL_TOOL && call.status === "done";

export function goalSummary(report: api.ToolCall): string {
  const given = report.arguments;
  const summary =
    typeof given === "object" && given !== null && "summary" in given ? given.summary : "";
  return typeof summary === "string" ? summary.trim() : "";
}

export function resultText(result: string): string {
  try {
    const parsed: unknown = JSON.parse(result);
    return typeof parsed === "object" && parsed !== null ? JSON.stringify(parsed, null, 2) : result;
  } catch {
    return result;
  }
}
