import { For, Show, createResource, createSignal, untrack } from "solid-js";

import * as api from "../api";
import { AccessLock } from "../components/AccessLock";
import { Button } from "../components/Button";
import { Card } from "../components/Card";
import { CategoryField, categoriesIn } from "../components/Categories";
import { ChoiceGroup, withSaved } from "../components/ChoiceGroup";
import { DeleteCard } from "../components/DeleteCard";
import { SwitchField, TextField } from "../components/Field";
import { ModelField } from "../components/ModelField";
import { Notice } from "../components/Notice";
import { Opened } from "../components/Opened";
import { Page } from "../components/Page";
import { Pill } from "../components/Pill";
import { SkillPicker } from "../components/SkillPicker";
import { Tabs } from "../components/Stat";
import { createFormFailure } from "../failure";
import { useNav } from "../nav";
import { gradeLabel, plainLine } from "../tools";
import { Suggestions } from "./Suggestions";

type Tab = "settings" | "suggestions";
const TABS: { key: Tab; label: string }[] = [
  { key: "settings", label: "Settings" },
  { key: "suggestions", label: "Suggestions" },
];

const ANY_MODEL = { value: "", label: "Any model" };
const FIELDS = ["/name", "/description", "/category", "/instructions"];
const GONE = "Synevyr has no tool by this name now. Turn it off to take it off this playbook.";
const ALLOWED = `While this playbook works, this tool's calls run without asking you, even at G2, up to ${api.MAX_PREAUTHORIZED_CALLS} in one answer. A call past that waits for you.`;
const LOCKED = "Runs at G3, and a playbook can't pre-authorize a tool at G3.";
const KEPT = `${LOCKED} This playbook's pre-authorization is kept and works again once the tool is below G3.`;

export interface PlaybookEditorProps {
  name: string | null;
  onRenamed?: (from: string, to: string) => void;
}

export function PlaybookEditor(props: PlaybookEditorProps) {
  return (
    <Opened name={props.name} kind="Playbook" back={{ to: "playbooks" }} list={api.playbooks}>
      {(original) => (
        <Editor original={original} onRenamed={(from, to) => props.onRenamed?.(from, to)} />
      )}
    </Opened>
  );
}

interface Choice {
  name: string;
  tool: api.Tool | undefined;
}

const allowable = (choice: Choice) => choice.tool !== undefined && choice.tool.grade !== "G3";

function choicesFrom(listed: api.Tool[], saved: string[]): Choice[] {
  return withSaved(
    listed.map((tool) => tool.name),
    saved,
  ).map((name) => ({ name, tool: listed.find((tool) => tool.name === name) }));
}

const toggled = (all: string[], name: string, on: boolean) =>
  on ? [...all.filter((kept) => kept !== name), name] : all.filter((kept) => kept !== name);

interface EditorProps {
  original: api.Playbook | undefined;
  onRenamed: (from: string, to: string) => void;
}

function Editor(props: EditorProps) {
  const go = useNav();
  const [tools] = createResource(api.tools);
  const [models] = createResource(api.models);
  const [skills] = createResource(api.skills);
  const [playbooks] = createResource(api.playbooks);
  const original = untrack(() => props.original);
  const [name, setName] = createSignal(original?.name ?? "");
  const [description, setDescription] = createSignal(original?.description ?? "");
  const [category, setCategory] = createSignal(original?.category ?? "");
  const [instructions, setInstructions] = createSignal(original?.instructions ?? "");
  const [model, setModel] = createSignal(original?.model ?? ANY_MODEL.value);
  const [offered, setOffered] = createSignal(original?.tools ?? []);
  const [allowed, setAllowed] = createSignal(original?.preauthorized ?? []);
  const [included, setIncluded] = createSignal(original?.skills ?? []);
  const [sent, setSent] = createSignal<api.SavePlaybook>();
  const [busy, setBusy] = createSignal(false);
  const [tab, setTab] = createSignal<Tab>("settings");
  const kept = (saved: api.Playbook) => {
    setDescription(saved.description);
    setInstructions(saved.instructions);
    setIncluded(saved.skills);
  };

  const choices = () => {
    const listed = api.loaded(tools);
    return listed ? choicesFrom(listed, original?.tools ?? []) : [];
  };
  const shows = (name: string) => choices().find((choice) => choice.name === name);
  const allowShown = (name: string) => {
    const choice = shows(name);
    return choice !== undefined && offered().includes(name) && allowable(choice);
  };
  const skillShown = (name: string) => {
    const listed = api.loaded(skills);
    return (
      listed !== undefined &&
      withSaved(
        listed.map((skill) => skill.name),
        original?.skills ?? [],
      ).includes(name)
    );
  };
  const onScreen = () => [
    ...FIELDS,
    ...(sent()?.skills ?? []).flatMap((name, at) => (skillShown(name) ? [`/skills/${at}`] : [])),
    ...(sent()?.tools ?? []).flatMap((name, at) => (shows(name) ? [`/tools/${at}`] : [])),
    ...(sent()?.preauthorized ?? []).flatMap((name, at) =>
      allowShown(name) ? [`/preauthorized/${at}`] : [],
    ),
  ];
  const failure = createFormFailure(onScreen);
  const errorFor = (list: "skills" | "tools" | "preauthorized", name: string) => {
    const at = sent()?.[list].indexOf(name) ?? -1;
    return at === -1 ? undefined : failure.errorAt(`/${list}/${at}`);
  };

  const typed = (field: string, set: (value: string) => void) => (value: string) => {
    set(value);
    failure.clearAt(field);
  };
  const offer = (name: string, on: boolean) => {
    failure.clearInside("/tools");
    failure.clearInside("/preauthorized");
    setOffered((all) => toggled(all, name, on));
    if (!on) setAllowed((all) => toggled(all, name, false));
  };
  const allow = (name: string, on: boolean) => {
    failure.clearInside("/preauthorized");
    setAllowed((all) => toggled(all, name, on));
  };
  const include = (chosen: string[]) => {
    failure.clearInside("/skills");
    setIncluded(chosen);
  };

  const spec = (): api.SavePlaybook => ({
    name: name(),
    description: description(),
    category: category(),
    instructions: instructions(),
    skills: included(),
    tools: offered(),
    preauthorized: allowed().filter((kept) => {
      const choice = shows(kept);
      const held = original?.preauthorized.includes(kept) ?? false;
      return offered().includes(kept) && (choice === undefined || allowable(choice) || held);
    }),
    model: model() === ANY_MODEL.value ? null : model(),
    ...(original ? { replaces: original.name } : {}),
  });

  const save = async () => {
    if (busy()) return;
    const sending = spec();
    setSent(sending);
    setBusy(true);
    try {
      const saved = await api.savePlaybook(sending);
      if (original && original.name !== saved.name) props.onRenamed(original.name, saved.name);
      go({ to: "playbooks" });
    } catch (error) {
      failure.fail(error);
      setBusy(false);
    }
  };

  const remove = async () => {
    if (!original) return;
    try {
      await api.removePlaybook(original.name);
      go({ to: "playbooks" });
    } catch (error) {
      failure.fail(error);
    }
  };

  return (
    <Page
      title={original ? original.name : "New Playbook"}
      lead="A role a model takes on: what it does, the tools it may call and the model it runs on."
      actions={
        <>
          <Button icon="back" onClick={() => go({ to: "playbooks" })}>
            Back
          </Button>
          <Button kind="primary" onClick={() => void save()}>
            Save
          </Button>
        </>
      }
    >
      <Show when={failure.banner()}>{(message) => <Notice kind="error">{message()}</Notice>}</Show>
      <Show when={original}>
        {(saved) => (
          <>
            <Tabs tabs={TABS} current={tab()} onSelect={setTab} />
            <Show when={tab() === "suggestions"}>
              <Suggestions playbook={saved().name} onKept={kept} />
            </Show>
          </>
        )}
      </Show>
      <Show when={tab() === "settings"}>
        <Card>
          <AccessLock gate={original?.gate} />
          <div class="form-pair">
            <TextField
              label="Name"
              value={name()}
              onInput={typed("/name", setName)}
              placeholder="Researcher"
              error={failure.errorAt("/name")}
            />
            <TextField
              label="What it's for (optional)"
              value={description()}
              onInput={typed("/description", setDescription)}
              placeholder="Finds sources and sums up what they say"
              error={failure.errorAt("/description")}
            />
          </div>
          <CategoryField
            value={category()}
            inUse={categoriesIn(api.loaded(playbooks) ?? [])}
            hint="Playbooks with the same category are listed together. Pick one below or type a new one."
            error={failure.errorAt("/category")}
            onChange={typed("/category", setCategory)}
          />
          <TextField
            label="Instructions"
            multiline
            value={instructions()}
            onInput={typed("/instructions", setInstructions)}
            placeholder="Search before you answer. Name the source of every fact."
            hint="Sent to the model before every conversation or step it works on."
            error={failure.errorAt("/instructions")}
          />
          <ModelField
            models={api.loaded(models)?.models ?? []}
            value={model()}
            first={ANY_MODEL}
            onChange={setModel}
          />
        </Card>
        <Card
          title="Skills"
          detail="Know-how this playbook includes. The model gets each one after the instructions, in this order."
        >
          <Show when={api.loaded(skills)}>
            {(listed) => (
              <SkillPicker
                skills={listed()}
                saved={original?.skills ?? []}
                chosen={included()}
                errorFor={(name) => errorFor("skills", name)}
                onChange={include}
              />
            )}
          </Show>
          <Show when={skills.error}>
            {(error) => (
              <Notice kind="error">
                Couldn't load the skills. {api.failureOf(error()).message}
              </Notice>
            )}
          </Show>
        </Card>
        <Card title="Tools" detail="The tools a model may call while it works in this role.">
          <For each={choices()}>
            {(choice) => (
              <ToolChoice
                choice={choice}
                offered={offered().includes(choice.name)}
                allowed={allowed().includes(choice.name)}
                offerError={errorFor("tools", choice.name)}
                allowError={errorFor("preauthorized", choice.name)}
                onOffer={(on) => offer(choice.name, on)}
                onAllow={(on) => allow(choice.name, on)}
              />
            )}
          </For>
          <Show when={tools.error}>
            {(error) => (
              <Notice kind="error">
                Couldn't load the tools. {api.failureOf(error()).message}
              </Notice>
            )}
          </Show>
        </Card>
        <Show when={original}>
          <DeleteCard
            thing="Playbook"
            detail="What it remembered goes with it. A playbook a workflow step uses stays until that step picks another."
            onDelete={remove}
          />
        </Show>
      </Show>
    </Page>
  );
}

interface ToolChoiceProps {
  choice: Choice;
  offered: boolean;
  allowed: boolean;
  offerError: string | undefined;
  allowError: string | undefined;
  onOffer: (on: boolean) => void;
  onAllow: (on: boolean) => void;
}

function ToolChoice(props: ToolChoiceProps) {
  const hint = () => {
    const tool = props.choice.tool;
    return tool ? `${gradeLabel(tool.grade)}. ${plainLine(tool)}` : GONE;
  };
  const more = () => {
    if (!props.offered || props.choice.tool === undefined) return undefined;
    return allowable(props.choice) ? (
      <SwitchField
        label="Pre-authorize"
        checked={props.allowed}
        hint={ALLOWED}
        error={props.allowError}
        onChange={(on) => props.onAllow(on)}
      />
    ) : (
      <p class="field-hint">{props.allowed ? KEPT : LOCKED}</p>
    );
  };
  return (
    <ChoiceGroup label={props.choice.name} more={more()}>
      <SwitchField
        label={props.choice.name}
        checked={props.offered}
        mark={
          <Show when={props.choice.tool === undefined}>
            <Pill kind="error">Missing</Pill>
          </Show>
        }
        hint={hint()}
        error={props.offerError}
        onChange={(on) => props.onOffer(on)}
      />
    </ChoiceGroup>
  );
}
