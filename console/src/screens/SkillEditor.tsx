import { Show, createResource, createSignal, untrack } from "solid-js";

import * as api from "../api";
import { Button } from "../components/Button";
import { Card } from "../components/Card";
import { CategoryField, categoriesIn } from "../components/Categories";
import { DeleteCard } from "../components/DeleteCard";
import { TextField } from "../components/Field";
import { Notice } from "../components/Notice";
import { Opened } from "../components/Opened";
import { Page } from "../components/Page";
import { createFormFailure } from "../failure";
import { useNav } from "../nav";

const FIELDS = ["/name", "/replaces", "/description", "/category", "/text"];

export interface SkillEditorProps {
  name: string | null;
}

export function SkillEditor(props: SkillEditorProps) {
  return (
    <Opened name={props.name} kind="Skill" back={{ to: "skills" }} list={api.skills}>
      {(original) => <Editor original={original} />}
    </Opened>
  );
}

function Editor(props: { original: api.Skill | undefined }) {
  const go = useNav();
  const [skills] = createResource(api.skills);
  const original = untrack(() => props.original);
  const [name, setName] = createSignal(original?.name ?? "");
  const [description, setDescription] = createSignal(original?.description ?? "");
  const [category, setCategory] = createSignal(original?.category ?? "");
  const [text, setText] = createSignal(original?.text ?? "");
  const [busy, setBusy] = createSignal(false);
  const failure = createFormFailure(() => FIELDS);
  const nameError = () => failure.errorAt("/name") ?? failure.errorAt("/replaces");

  const typed = (fields: string[], set: (value: string) => void) => (value: string) => {
    set(value);
    fields.forEach((field) => failure.clearAt(field));
  };

  const save = async () => {
    if (busy()) return;
    setBusy(true);
    try {
      await api.saveSkill({
        name: name(),
        description: description(),
        category: category(),
        text: text(),
        ...(original ? { replaces: original.name } : {}),
      });
      go({ to: "skills" });
    } catch (error) {
      failure.fail(error);
      setBusy(false);
    }
  };

  const remove = async () => {
    if (!original) return;
    try {
      await api.removeSkill(original.name);
      go({ to: "skills" });
    } catch (error) {
      failure.fail(error);
    }
  };

  return (
    <Page
      title={original ? original.name : "New Skill"}
      lead="Know-how a playbook includes: the steps to follow and the checks to make."
      actions={
        <>
          <Button icon="back" onClick={() => go({ to: "skills" })}>
            Back
          </Button>
          <Button kind="primary" onClick={() => void save()}>
            Save
          </Button>
        </>
      }
    >
      <Show when={failure.banner()}>{(message) => <Notice kind="error">{message()}</Notice>}</Show>
      <Card>
        <div class="form-pair">
          <TextField
            label="Name"
            value={name()}
            onInput={typed(["/name", "/replaces"], setName)}
            placeholder="Source checking"
            error={nameError()}
          />
          <TextField
            label="What it's for (optional)"
            value={description()}
            onInput={typed(["/description"], setDescription)}
            placeholder="Checks each claim against where it came from"
            error={failure.errorAt("/description")}
          />
        </div>
        <CategoryField
          value={category()}
          inUse={categoriesIn(api.loaded(skills) ?? [])}
          hint="The Skills page groups skills by it. Pick one below or type a new one."
          error={failure.errorAt("/category")}
          onChange={typed(["/category"], setCategory)}
        />
        <TextField
          label="Know-how"
          multiline
          value={text()}
          onInput={typed(["/text"], setText)}
          placeholder="Name the source of every fact. Say when two sources disagree."
          hint="Sent to the model after the instructions of every playbook that includes this skill."
          error={failure.errorAt("/text")}
        />
      </Card>
      <Show when={original}>
        <DeleteCard
          thing="Skill"
          detail="A skill a playbook includes stays until you take it out of that playbook."
          onDelete={remove}
        />
      </Show>
    </Page>
  );
}
