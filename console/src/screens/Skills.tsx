import { For, Show, createResource } from "solid-js";

import * as api from "../api";
import { Button } from "../components/Button";
import { Card, CardList } from "../components/Card";
import { Notice } from "../components/Notice";
import { Page } from "../components/Page";
import { useNav } from "../nav";

export function Skills() {
  const go = useNav();
  const [skills] = createResource(api.skills);
  const [playbooks] = createResource(api.playbooks);
  const create = () => go({ to: "skill", name: null });
  const listed = () => (playbooks.loading ? undefined : api.loaded(skills));
  const including = (all: api.Playbook[], skill: string) =>
    all
      .filter((playbook) => playbook.skills.includes(skill))
      .map((playbook) => playbook.name)
      .join(", ") || "No playbook yet";

  return (
    <Page
      title="Skills"
      lead="Know-how a playbook can include: steps to follow and checks to make, written once and shared."
      actions={
        <Button kind="primary" icon="plus" onClick={create}>
          New Skill
        </Button>
      }
    >
      <Show when={listed()}>
        {(list) => (
          <Show
            when={list().length > 0}
            fallback={
              <Card
                icon="skills"
                title="No skills yet"
                detail="A skill holds know-how, such as how to check a source. Include it in a playbook, and every model working in that role gets it."
                actions={
                  <Button kind="primary" onClick={create}>
                    New Skill
                  </Button>
                }
              />
            }
          >
            <CardList>
              <For each={list()}>
                {(skill) => (
                  <Card
                    icon="skills"
                    title={skill.name}
                    detail={skill.description}
                    actions={
                      <Button onClick={() => go({ to: "skill", name: skill.name })}>Edit</Button>
                    }
                  >
                    <Show when={api.loaded(playbooks)}>
                      {(all) => (
                        <dl class="facts">
                          <dt>Playbooks</dt>
                          <dd>{including(all(), skill.name)}</dd>
                        </dl>
                      )}
                    </Show>
                  </Card>
                )}
              </For>
            </CardList>
          </Show>
        )}
      </Show>
      <Show when={skills.error}>
        {(error) => (
          <Notice kind="error">Couldn't load the skills. {api.failureOf(error()).message}</Notice>
        )}
      </Show>
    </Page>
  );
}
