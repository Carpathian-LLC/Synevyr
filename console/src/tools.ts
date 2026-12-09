import * as api from "./api";

const PLAIN: Record<string, string> = {
  "math.calculate": "Works out arithmetic, so the sums in an answer come out right.",
  "memory.search": "Searches the facts you kept for this playbook, older ones included.",
  "memory.suggest":
    "Suggests a fact for this playbook to remember. It waits in Memories until you keep it.",
  "runs.read_output": "Reads what a workflow run produced, step by step.",
  "time.now": "Tells the model today's date and the time.",
  "web.fetch": "Reads a web page at an address the model picks.",
};

export function plainLine(tool: api.Tool): string {
  const own = tool.description.trim();
  const end = own.search(/[.!?](\s|$)/);
  return PLAIN[tool.name] ?? (end === -1 ? own : own.slice(0, end + 1));
}

const GRADE_WORDS: Record<api.Grade, string> = {
  G0: "Runs at once, only reads",
  G1: "Runs at once, makes a change on your machine you can undo",
  G2: "Asks you first, reaches outside your machine",
  G3: "Asks you first, can't be undone",
};

export const gradeLabel = (grade: api.Grade) => `${grade} · ${GRADE_WORDS[grade]}`;

export const gradesFrom = (floor: api.Grade) => api.GRADES.slice(api.GRADES.indexOf(floor));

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
