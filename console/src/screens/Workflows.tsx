import { For, Show, createResource } from "solid-js";

import * as api from "../api";
import { Button } from "../components/Button";
import { Card, CardList } from "../components/Card";
import { Notice } from "../components/Notice";
import { Page } from "../components/Page";
import { useNav } from "../nav";
import { plural } from "../text";
import { useWorkspaces } from "../workspace";

const playbooksIn = (workflow: api.Workflow) =>
  plural(workflow.boxes.filter((box) => box.kind === "playbook").length, "playbook");

export function Workflows() {
  const go = useNav();
  const choice = useWorkspaces();
  const current = () => choice?.current();
  const [workflows] = createResource(
    () => current()?.id,
    (id) => api.workflows(id),
  );

  return (
    <Page
      title="Workflows"
      lead="Playbooks joined by arrows, so one leads to the next."
      actions={
        <Show when={current()}>
          <Button kind="primary" icon="plus" onClick={() => go({ to: "workflow", name: null })}>
            New Workflow
          </Button>
        </Show>
      }
    >
      <Show
        when={current()}
        fallback={
          <Card
            icon="workspaces"
            title="No workspaces yet"
            detail="Make one with the switcher at the top of the sidebar."
          />
        }
      >
        <Show when={api.loaded(workflows)}>
          {(list) => (
            <Show
              when={list().length > 0}
              fallback={
                <Card
                  icon="workflows"
                  title="No workflows yet"
                  detail="Make one to run playbooks one after another."
                />
              }
            >
              <CardList>
                <For each={list()}>
                  {(workflow) => (
                    <Card
                      icon="workflows"
                      title={workflow.name}
                      detail={workflow.description || undefined}
                      actions={
                        <div class="row">
                          <span class="card-detail">{playbooksIn(workflow)}</span>
                          <Button onClick={() => go({ to: "workflow", name: workflow.name })}>
                            Edit
                          </Button>
                        </div>
                      }
                    />
                  )}
                </For>
              </CardList>
            </Show>
          )}
        </Show>
      </Show>
      <Show when={workflows.error}>
        {(error) => (
          <Notice kind="error">
            Couldn't load the workflows. {api.failureOf(error()).message}
          </Notice>
        )}
      </Show>
    </Page>
  );
}
