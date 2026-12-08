import { Index, Show, createResource, createSignal } from "solid-js";

import * as api from "../api";
import { Card, CardList } from "../components/Card";
import { SelectField } from "../components/Field";
import { Notice } from "../components/Notice";
import { Page } from "../components/Page";
import { Revealed } from "../components/Revealed";
import { createFormFailure } from "../failure";
import { gradeLabel, gradesFrom, plainLine } from "../tools";

export function Toolkit() {
  const [tools, { mutate }] = createResource(api.tools);
  const saved = (tool: api.Tool) =>
    mutate((all) => all?.map((known) => (known.name === tool.name ? tool : known)));

  return (
    <Page
      title="Toolkit"
      lead="The tools models can call while they answer. From G2 up, a tool asks you before each call."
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

function ToolCard(props: { tool: api.Tool; onSaved: (tool: api.Tool) => void }) {
  const [choosing, setChoosing] = createSignal<api.Grade>();
  const failure = createFormFailure(() => ["/grade"]);
  const floor = () => props.tool.floor;

  const choose = async (value: string) => {
    const grade = api.GRADES.find((known) => known === value);
    if (!grade) return;
    setChoosing(grade);
    failure.clear();
    try {
      props.onSaved(await api.gradeTool(props.tool.name, grade));
    } catch (error) {
      failure.fail(error);
    } finally {
      setChoosing();
    }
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
        label="Grade"
        value={choosing() ?? props.tool.grade}
        choices={gradesFrom(floor()).map((grade) => ({ value: grade, label: gradeLabel(grade) }))}
        hint={floor() === "G0" ? undefined : `The lowest it can go is ${floor()}.`}
        error={failure.errorAt("/grade")}
        onChange={(value) => void choose(value)}
      />
      <Show when={failure.banner()}>
        {(message) => (
          <Notice kind="error">
            Couldn't change the grade of <Revealed text={props.tool.name} />. {message()}
          </Notice>
        )}
      </Show>
    </Card>
  );
}
