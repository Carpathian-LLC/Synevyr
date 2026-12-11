import type * as api from "./api";
import { type Spot, nextSpot } from "./canvas";

export interface WorkflowDraft {
  boxes: api.WorkflowBox[];
  arrows: api.WorkflowArrow[];
}

export type Chosen = { box: number } | { arrow: number };

export const WAIT_NAME = "Wait for My OK";

export const RULES: { kind: api.RuleKind; label: string }[] = [
  { kind: "always", label: "Always" },
  { kind: "model_decides", label: "The Model Decides" },
  { kind: "you_decide", label: "You Decide" },
  { kind: "answer_mentions", label: "Answer Mentions" },
  { kind: "file_exists", label: "File Exists" },
  { kind: "otherwise", label: "Otherwise" },
];

export const ruleLabel = (kind: api.RuleKind) =>
  RULES.find((rule) => rule.kind === kind)?.label ?? kind;

export function blankRule(kind: api.RuleKind): api.ArrowRule {
  if (kind === "model_decides") return { kind, purpose: "" };
  if (kind === "answer_mentions") return { kind, words: "" };
  if (kind === "file_exists") return { kind, file: "" };
  return { kind };
}

function ruleLine(rule: api.ArrowRule): string {
  if (rule.kind === "answer_mentions" && rule.words.trim()) return `Mentions ${rule.words.trim()}`;
  if (rule.kind === "file_exists" && rule.file.trim()) return `${rule.file.trim()} exists`;
  return ruleLabel(rule.kind);
}

export const arrowLine = (arrow: api.WorkflowArrow) =>
  arrow.rules.length === 0 ? "Always" : arrow.rules.map(ruleLine).join(", ");

export const boxName = (box: api.WorkflowBox) =>
  box.kind === "playbook" ? box.playbook : WAIT_NAME;

export const nextId = (boxes: readonly api.WorkflowBox[]) =>
  boxes.reduce((most, box) => Math.max(most, box.id + 1), 0);

export function withBox(draft: WorkflowDraft, work: api.BoxWork, spot?: Spot): WorkflowDraft {
  const last = draft.boxes.at(-1);
  const place = spot ?? nextSpot(last && { x: last.x, y: last.y });
  const box: api.WorkflowBox = { ...work, id: nextId(draft.boxes), x: place.x, y: place.y };
  return { ...draft, boxes: [...draft.boxes, box] };
}

export const withoutBox = (draft: WorkflowDraft, id: number): WorkflowDraft => ({
  boxes: draft.boxes.filter((box) => box.id !== id),
  arrows: draft.arrows.filter((arrow) => arrow.from !== id && arrow.to !== id),
});

export const withoutArrow = (draft: WorkflowDraft, at: number): WorkflowDraft => ({
  ...draft,
  arrows: draft.arrows.filter((_, index) => index !== at),
});

export function joined(draft: WorkflowDraft, from: number, to: number): WorkflowDraft {
  const known = draft.arrows.some((arrow) => arrow.from === from && arrow.to === to);
  if (from === to || known) return draft;
  return { ...draft, arrows: [...draft.arrows, { from, to, rules: [] }] };
}

export const arrowAt = (field: string | undefined) => {
  const found = /^\/arrows\/(\d+)\//.exec(field ?? "");
  return found ? Number(found[1]) : undefined;
};

export const RULE_TEXT: Partial<Record<api.RuleKind, { key: string; label: string }>> = {
  model_decides: { key: "purpose", label: "What This Path Is For" },
  answer_mentions: { key: "words", label: "Words" },
  file_exists: { key: "file", label: "File Name" },
};

export function textOf(rule: api.ArrowRule): string {
  if (rule.kind === "model_decides") return rule.purpose;
  if (rule.kind === "answer_mentions") return rule.words;
  if (rule.kind === "file_exists") return rule.file;
  return "";
}

export function withText(rule: api.ArrowRule, text: string): api.ArrowRule {
  if (rule.kind === "model_decides") return { kind: rule.kind, purpose: text };
  if (rule.kind === "answer_mentions") return { kind: rule.kind, words: text };
  if (rule.kind === "file_exists") return { kind: rule.kind, file: text };
  return rule;
}

export const ruleFields = (arrow: number, rules: readonly api.ArrowRule[]) =>
  rules.flatMap((rule, at) => {
    const field = RULE_TEXT[rule.kind];
    return field ? [`/arrows/${arrow}/rules/${at}/${field.key}`] : [];
  });
