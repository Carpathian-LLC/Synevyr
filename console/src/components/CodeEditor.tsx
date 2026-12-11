import { defaultKeymap, history, historyKeymap, indentWithTab } from "@codemirror/commands";
import { css } from "@codemirror/lang-css";
import { html } from "@codemirror/lang-html";
import { javascript } from "@codemirror/lang-javascript";
import { json } from "@codemirror/lang-json";
import { markdown } from "@codemirror/lang-markdown";
import { python } from "@codemirror/lang-python";
import {
  HighlightStyle,
  bracketMatching,
  indentOnInput,
  syntaxHighlighting,
} from "@codemirror/language";
import { highlightSelectionMatches, search, searchKeymap } from "@codemirror/search";
import { EditorState, type Extension } from "@codemirror/state";
import {
  EditorView,
  drawSelection,
  highlightActiveLine,
  highlightActiveLineGutter,
  highlightSpecialChars,
  keymap,
  lineNumbers,
  type ViewUpdate,
} from "@codemirror/view";
import { tags } from "@lezer/highlight";
import { onCleanup, onMount } from "solid-js";

export interface CodeEditorProps {
  path: string;
  text: string;
  readOnly?: boolean;
  onChange: (text: string) => void;
  onSave: () => void;
}

const LANGUAGES: [RegExp, () => Extension][] = [
  [/\.(md|markdown)$/i, () => markdown()],
  [/\.json$/i, () => json()],
  [/\.tsx$/i, () => javascript({ typescript: true, jsx: true })],
  [/\.ts$/i, () => javascript({ typescript: true })],
  [/\.jsx$/i, () => javascript({ jsx: true })],
  [/\.(js|mjs|cjs)$/i, () => javascript()],
  [/\.py$/i, () => python()],
  [/\.html?$/i, () => html()],
  [/\.css$/i, () => css()],
];

export const languageOf = (path: string): Extension =>
  LANGUAGES.find(([pattern]) => pattern.test(path))?.[1]() ?? [];

const colors = HighlightStyle.define([
  { tag: [tags.keyword, tags.operatorKeyword, tags.modifier], color: "var(--primary-light)" },
  { tag: [tags.string, tags.special(tags.string), tags.regexp], color: "var(--success)" },
  { tag: [tags.number, tags.bool, tags.null, tags.atom], color: "var(--running-text)" },
  { tag: [tags.typeName, tags.className, tags.tagName], color: "var(--running-text)" },
  { tag: [tags.comment, tags.meta], color: "var(--text-faint)", fontStyle: "italic" },
  { tag: [tags.propertyName, tags.attributeName], color: "var(--text-muted)" },
  { tag: tags.heading, color: "var(--text)", fontWeight: "var(--weight-bold)" },
  { tag: tags.strong, fontWeight: "var(--weight-bold)" },
  { tag: tags.emphasis, fontStyle: "italic" },
  { tag: [tags.link, tags.url], color: "var(--link)", textDecoration: "underline" },
  { tag: tags.invalid, color: "var(--error-text)" },
]);

const look = EditorView.theme(
  {
    "&": { color: "var(--text)", backgroundColor: "var(--ground-deep)", height: "100%" },
    "&.cm-focused": { outline: "none" },
    ".cm-scroller": { fontFamily: "var(--font-mono)", fontSize: "var(--text-sm)" },
    ".cm-content": { caretColor: "var(--primary-light)" },
    ".cm-cursor": { borderLeftColor: "var(--primary-light)" },
    ".cm-gutters": {
      backgroundColor: "var(--ground-deep)",
      color: "var(--text-faint)",
      borderRight: "var(--border-width) solid var(--border-subtle)",
    },
    ".cm-activeLine, .cm-activeLineGutter": { backgroundColor: "var(--surface)" },
    "&.cm-focused .cm-selectionBackground, .cm-selectionBackground": {
      backgroundColor: "var(--primary-hover)",
    },
    ".cm-searchMatch": { backgroundColor: "var(--running-tint)" },
    ".cm-searchMatch-selected": { backgroundColor: "var(--primary-hover)" },
    ".cm-selectionMatch": { backgroundColor: "var(--quiet-tint)" },
    ".cm-matchingBracket": { color: "var(--text)", backgroundColor: "var(--quiet-tint)" },
    ".cm-panels": {
      backgroundColor: "var(--ground)",
      color: "var(--text)",
      borderTop: "var(--border-width) solid var(--border)",
    },
    ".cm-panels input, .cm-panels button": { fontFamily: "var(--font-body)" },
    ".cm-textfield": {
      backgroundColor: "var(--surface)",
      color: "var(--text)",
      border: "var(--border-width) solid var(--border)",
      borderRadius: "var(--radius-sm)",
    },
    ".cm-button": {
      backgroundImage: "none",
      backgroundColor: "var(--surface)",
      color: "var(--text)",
      border: "var(--border-width) solid var(--border)",
      borderRadius: "var(--radius-sm)",
    },
  },
  { dark: true },
);

export function CodeEditor(props: CodeEditorProps) {
  let host: HTMLDivElement | undefined;
  let view: EditorView | undefined;

  const changed = (update: ViewUpdate) => {
    if (update.docChanged) props.onChange(update.state.doc.toString());
  };

  const stateFor = (path: string, text: string, readOnly: boolean) =>
    EditorState.create({
      doc: text,
      extensions: [
        lineNumbers(),
        highlightActiveLineGutter(),
        highlightSpecialChars(),
        history(),
        drawSelection(),
        indentOnInput(),
        bracketMatching(),
        highlightActiveLine(),
        highlightSelectionMatches(),
        search({ top: true }),
        syntaxHighlighting(colors),
        languageOf(path),
        look,
        EditorState.readOnly.of(readOnly),
        keymap.of([
          {
            key: "Mod-s",
            preventDefault: true,
            run: () => {
              props.onSave();
              return true;
            },
          },
          ...defaultKeymap,
          ...historyKeymap,
          ...searchKeymap,
          indentWithTab,
        ]),
        EditorView.updateListener.of(changed),
      ],
    });

  onMount(() => {
    if (!host) return;
    view = new EditorView({
      parent: host,
      state: stateFor(props.path, props.text, props.readOnly === true),
    });
  });
  onCleanup(() => view?.destroy());

  return <div ref={host} class="code-editor" aria-label={`Text of ${props.path}`} />;
}
