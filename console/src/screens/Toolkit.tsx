import { For, Index, Show, createResource, createSignal, createUniqueId } from "solid-js";

import * as api from "../api";
import { Card, CardList } from "../components/Card";
import { Confirm } from "../components/Confirm";
import { DialogButton } from "../components/Dialog";
import { SelectField } from "../components/Field";
import { Notice } from "../components/Notice";
import { Page } from "../components/Page";
import { Revealed } from "../components/Revealed";
import { createFormFailure } from "../failure";
import { keepFocus } from "../focus";
import { AUTO, AUTO_LABEL, autoWarning, gradeLabel, gradesFrom, plainLine } from "../tools";

const LEVELS: [string, string][] = [
  ["G0", "Only reads, like checking the time. Runs without asking."],
  [
    "G1",
    "Changes things on this computer that you can undo, like a file in the model's workspace. Runs without asking.",
  ],
  ["G2", "Reaches outside this computer, like reading a web page. Asks you first."],
  ["G3", "Can't be undone, or acts for you in another service. Asks you every time."],
  [
    "Auto",
    "Never asks, whatever the tool does. Use it only for tools you trust. Every call is still recorded.",
  ],
];

export function Toolkit() {
  const [tools, { mutate }] = createResource(api.tools);
  const saved = (tool: api.Tool) =>
    mutate((all) => all?.map((known) => (known.name === tool.name ? tool : known)));

  return (
    <Page
      title="Toolkit"
      lead={
        <>
          Tools let a model do things while it works, like read a web page or run code. A tool's
          level decides whether it asks you first.
          <LevelsHelp />
        </>
      }
    >
      <Show when={api.loaded(tools)}>
        {(found) => (
          <CardList>
            <Index each={found()}>{(tool) => <ToolCard tool={tool()} onSaved={saved} />}</Index>
          </CardList>
        )}
      </Show>
      <Show when={tools.error}>
        {(error) => (
          <Notice kind="error">Couldn't load the tools. {api.failureOf(error()).message}</Notice>
        )}
      </Show>
    </Page>
  );
}

function LevelsHelp() {
  const most = api.MAX_PREAUTHORIZED_CALLS;
  return (
    <DialogButton label="How levels work" icon="help" title="Tool levels">
      <p>
        Every tool has a level. It says how much the tool can change, and whether it waits for your
        OK.
      </p>
      <dl class="facts">
        <For each={LEVELS}>
          {([level, meaning]) => (
            <>
              <dt>{level}</dt>
              <dd>{meaning}</dd>
            </>
          )}
        </For>
      </dl>
      <p>Each tool has a lowest level and can't go below it, except to Auto.</p>
      <p>
        A playbook can let one of its G2 tools run without asking, up to {most} calls an answer. Let
        It Run does the same for the rest of a chat or run, up to {most} calls.
      </p>
    </DialogButton>
  );
}

function ToolCard(props: { tool: api.Tool; onSaved: (tool: api.Tool) => void }) {
  const [choosing, setChoosing] = createSignal<string>();
  const [asking, setAsking] = createSignal(false);
  const failure = createFormFailure(() => ["/grade"]);
  const questionId = createUniqueId();
  const floor = () => props.tool.floor;
  const level = () => choosing() ?? (props.tool.auto === true ? AUTO : props.tool.grade);
  let back: () => void = () => undefined;

  const save = async (value: string, change: Promise<api.Tool>) => {
    setChoosing(value);
    failure.clear();
    try {
      props.onSaved(await change);
    } catch (error) {
      failure.fail(error);
    } finally {
      setChoosing();
    }
  };

  const leaveAuto = async (name: string, grade: api.Grade) => {
    const off = await api.autoTool(name, false);
    props.onSaved(off);
    return off.grade === grade ? off : api.gradeTool(name, grade);
  };

  const choose = (value: string) => {
    const name = props.tool.name;
    const grade = api.GRADES.find((known) => known === value);
    if (grade) {
      const auto = props.tool.auto === true;
      void save(grade, auto ? leaveAuto(name, grade) : api.gradeTool(name, grade));
    } else if (value === AUTO && autoWarning(props.tool.grade)) {
      back = keepFocus();
      failure.clear();
      setChoosing(AUTO);
      setAsking(true);
    } else if (value === AUTO) {
      void save(AUTO, api.autoTool(name, true));
    }
  };

  const answer = (confirmed: boolean) => {
    setAsking(false);
    if (confirmed) void save(AUTO, api.autoTool(props.tool.name, true));
    else setChoosing();
    back();
  };

  return (
    <Card
      icon="toolkit"
      title={<Revealed text={props.tool.name} />}
      detail={<Revealed text={plainLine(props.tool)} />}
    >
      <Show when={props.tool.integration}>
        {(integration) => (
          <dl class="facts">
            <dt>Integration</dt>
            <dd>
              <Revealed text={integration()} />
            </dd>
          </dl>
        )}
      </Show>
      <SelectField
        label="Level"
        value={level()}
        choices={[
          ...gradesFrom(floor()).map((grade) => ({ value: grade, label: gradeLabel(grade) })),
          { value: AUTO, label: AUTO_LABEL },
        ]}
        hint={floor() === "G0" ? undefined : `The lowest it can go is ${floor()}.`}
        error={failure.errorAt("/grade")}
        onChange={choose}
      />
      <Show when={asking() && autoWarning(props.tool.grade)}>
        {(warning) => (
          <>
            <p id={questionId} class="confirm-question">
              Let <Revealed text={props.tool.name} /> run without asking? {warning()}, and it won't
              wait for you.
            </p>
            <Confirm
              label="Auto"
              confirm="Set to Auto"
              asking
              describedBy={questionId}
              onCancel={() => answer(false)}
              onConfirm={() => answer(true)}
            />
          </>
        )}
      </Show>
      <Show when={failure.banner()}>
        {(message) => (
          <Notice kind="error">
            Couldn't change the level of <Revealed text={props.tool.name} />. {message()}
          </Notice>
        )}
      </Show>
    </Card>
  );
}
