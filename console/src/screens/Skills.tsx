import { Show, createResource, createSignal } from "solid-js";

import * as api from "../api";
import { Button } from "../components/Button";
import { Card } from "../components/Card";
import { CategorySections } from "../components/Categories";
import { SwitchField } from "../components/Field";
import { Notice } from "../components/Notice";
import { Page } from "../components/Page";
import { Pill } from "../components/Pill";
import { useNav } from "../nav";
import { useWorkspaces } from "../workspace";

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
      .join(", ") || "Not in any playbook yet";
  const choice = useWorkspaces();
  const [switching, setSwitching] = createSignal<{ name: string; message: string }>();
  const switchedOn = (workspace: api.Workspace, name: string) =>
    !(workspace.skills_off ?? []).includes(name);
  const switchSkill = async (workspace: api.Workspace, name: string, on: boolean) => {
    setSwitching(undefined);
    try {
      await api.switchSkill(name, workspace.id, on);
      await choice?.reload();
    } catch (error) {
      setSwitching({ name, message: api.failureOf(error).message });
    }
  };

  return (
    <Page
      title="Skills"
      lead="Step-by-step instructions any playbook can use."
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
                detail="Write one, then include it in a playbook."
              />
            }
          >
            <CategorySections items={list()} filter="skills">
              {(skill) => (
                <Card
                  icon="skills"
                  title={skill.name}
                  detail={skill.description}
                  actions={
                    <Show when={!skill.carpathian_level} fallback={<Pill>From Carpathian</Pill>}>
                      <Button onClick={() => go({ to: "skill", name: skill.name })}>Edit</Button>
                    </Show>
                  }
                >
                  <Show when={api.loaded(playbooks)}>
                    {(all) => (
                      <dl class="facts">
                        <dt>Used in</dt>
                        <dd>{including(all(), skill.name)}</dd>
                      </dl>
                    )}
                  </Show>
                  <Show when={choice?.current()}>
                    {(workspace) => (
                      <SwitchField
                        label={`On in ${workspace().name}`}
                        checked={switchedOn(workspace(), skill.name)}
                        hint="When it's off, models working here don't see it."
                        error={switching()?.name === skill.name ? switching()?.message : undefined}
                        onChange={(on) => void switchSkill(workspace(), skill.name, on)}
                      />
                    )}
                  </Show>
                </Card>
              )}
            </CategorySections>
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
