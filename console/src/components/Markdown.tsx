import { GFM, parser } from "@lezer/markdown";
import type { JSX } from "solid-js";
import { createMemo, For } from "solid-js";

import { Revealed } from "./Revealed";

type Node = ReturnType<typeof parser.parse>["topNode"];

const markdown = parser.configure(GFM);

const MARKS = new Set([
  "CodeInfo",
  "CodeMark",
  "EmphasisMark",
  "HeaderMark",
  "LinkMark",
  "LinkTitle",
  "ListMark",
  "QuoteMark",
  "StrikethroughMark",
  "TableDelimiter",
  "URL",
]);

const HEADING = /^(?:ATX|Setext)Heading(\d)$/;
const LIST_START = /^\d+/;
const PAGE_HEADINGS = 2;
const DEEPEST_HEADING = 6;

export interface MarkdownProps {
  text: string;
}

export function Markdown(props: MarkdownProps) {
  const shown = createMemo(() => {
    const text = props.text.replaceAll("\r\n", "\n");
    return blocks(markdown.parse(text).topNode, text);
  });
  return <div class="markdown">{shown()}</div>;
}

function children(node: Node): Node[] {
  const found: Node[] = [];
  for (let child = node.firstChild; child; child = child.nextSibling) found.push(child);
  return found;
}

function blocks(node: Node, text: string): JSX.Element[] {
  return children(node).map((child) => block(child, text));
}

function block(node: Node, text: string): JSX.Element {
  const heading = HEADING.exec(node.name);
  if (heading) {
    const level = Math.min(Number(heading[1]) + PAGE_HEADINGS, DEEPEST_HEADING);
    return headingTag(level, inline(node, text));
  }
  switch (node.name) {
    case "Paragraph":
      return <p>{inline(node, text)}</p>;
    case "BulletList":
      return <ul>{blocks(node, text)}</ul>;
    case "OrderedList":
      return <ol start={startOf(node, text)}>{blocks(node, text)}</ol>;
    case "ListItem":
      return (
        <li>
          <For each={children(node)}>{(child) => listPart(child, text)}</For>
        </li>
      );
    case "Blockquote":
      return <blockquote>{blocks(node, text)}</blockquote>;
    case "FencedCode":
    case "CodeBlock":
      return (
        <pre>
          <code>{codeOf(node, text)}</code>
        </pre>
      );
    case "HorizontalRule":
      return <hr />;
    case "Table":
      return table(node, text);
    case "Task":
      return <p>{inline(node, text)}</p>;
    default:
      return MARKS.has(node.name) ? null : <p>{plain(text.slice(node.from, node.to))}</p>;
  }
}

function headingTag(level: number, content: JSX.Element[]): JSX.Element {
  if (level === 3) return <h3>{content}</h3>;
  if (level === 4) return <h4>{content}</h4>;
  if (level === 5) return <h5>{content}</h5>;
  return <h6>{content}</h6>;
}

function listPart(node: Node, text: string): JSX.Element {
  if (node.name === "Paragraph" || node.name === "Task") return inline(node, text);
  return block(node, text);
}

function startOf(node: Node, text: string): number | undefined {
  const mark = node.firstChild?.getChild("ListMark");
  const start = mark ? LIST_START.exec(text.slice(mark.from, mark.to)) : null;
  return start ? Number(start[0]) : undefined;
}

function codeOf(node: Node, text: string): JSX.Element {
  const lines = node.getChildren("CodeText").map((part) => text.slice(part.from, part.to));
  return plain(lines.join("\n"));
}

function table(node: Node, text: string): JSX.Element {
  const rows = children(node).filter((row) => row.name !== "TableDelimiter");
  const cells = (row: Node) => row.getChildren("TableCell").map((cell) => inline(cell, text));
  const [header, ...body] = rows;
  return (
    <table>
      {header && (
        <thead>
          <tr>
            <For each={cells(header)}>{(cell) => <th>{cell}</th>}</For>
          </tr>
        </thead>
      )}
      <tbody>
        <For each={body}>
          {(row) => (
            <tr>
              <For each={cells(row)}>{(cell) => <td>{cell}</td>}</For>
            </tr>
          )}
        </For>
      </tbody>
    </table>
  );
}

function inline(node: Node, text: string, from = node.from, to = node.to): JSX.Element[] {
  const out: JSX.Element[] = [];
  let at = from;
  for (const child of children(node)) {
    if (child.from >= to) break;
    if (child.from > at) out.push(plain(text.slice(at, child.from)));
    out.push(span(child, text));
    at = Math.max(at, child.to);
  }
  if (to > at) out.push(plain(text.slice(at, to)));
  return out;
}

function span(node: Node, text: string): JSX.Element {
  switch (node.name) {
    case "Emphasis":
      return <em>{inline(node, text)}</em>;
    case "StrongEmphasis":
      return <strong>{inline(node, text)}</strong>;
    case "Strikethrough":
      return <s>{inline(node, text)}</s>;
    case "InlineCode":
      return <code>{inline(node, text)}</code>;
    case "Link":
    case "Image":
      return link(node, text);
    case "Autolink":
      return address(node.getChild("URL") ?? node, text);
    case "Escape":
      return plain(text.slice(node.from + 1, node.to));
    case "HardBreak":
      return <br />;
    case "TaskMarker":
      return <input type="checkbox" disabled checked={/x/i.test(text.slice(node.from, node.to))} />;
    default:
      return MARKS.has(node.name) ? null : plain(text.slice(node.from, node.to));
  }
}

function link(node: Node, text: string): JSX.Element {
  const marks = node.getChildren("LinkMark");
  const close = marks.find((mark) => text.slice(mark.from, mark.to) === "]");
  const label = inline(node, text, node.from, close ? close.from : node.to);
  const url = node.getChild("URL");
  if (!url || node.name === "Image") return <>{label}</>;
  return (
    <>
      {label} {address(url, text)}
    </>
  );
}

function address(node: Node, text: string): JSX.Element {
  return <span class="markdown-address">{plain(text.slice(node.from, node.to))}</span>;
}

function plain(text: string): JSX.Element {
  return <Revealed text={text} />;
}
