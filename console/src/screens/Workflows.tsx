import { For, Show, createResource, createSignal } from "solid-js";

import * as api from "../api";
import { Button } from "../components/Button";
import { Card, CardList } from "../components/Card";
import { Launcher } from "../components/Launcher";
import { Notice } from "../components/Notice";
import { Page } from "../components/Page";
import { WorkflowLauncher } from "../components/WorkflowLauncher";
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
  const [launching, setLaunching] = createSignal<string>();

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
      <Show when={(api.loaded(workflows) ?? []).find((one) => one.name === launching())} keyed>
        {(spec) => (
          <Launcher
            title={`Run ${spec.name}`}
            detail="The first box works on what you give it here."
            onClose={() => setLaunching()}
          >
            <WorkflowLauncher workspace={current()?.id ?? 0} workflow={spec} />
          </Launcher>
        )}
      </Show>
      <Show when={current()}>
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
                          <Button
                            kind="primary"
                            icon="play"
                            label={`Run ${workflow.name}`}
                            onClick={() => setLaunching(workflow.name)}
                          >
                            Run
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
