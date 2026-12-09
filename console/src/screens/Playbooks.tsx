import { Show, createResource } from "solid-js";

import * as api from "../api";
import { Button } from "../components/Button";
import { Card } from "../components/Card";
import { CategorySections } from "../components/Categories";
import { Notice } from "../components/Notice";
import { Page } from "../components/Page";
import { useNav } from "../nav";
import { plural } from "../text";

export function Playbooks() {
  const go = useNav();
  const [playbooks] = createResource(api.playbooks);
  const create = () => go({ to: "playbook", name: null });

  return (
    <Page
      title="Playbooks"
      lead="Roles a model can take on: its instructions, the tools it may call and the model it runs on."
      actions={
        <Button kind="primary" icon="plus" onClick={create}>
          New Playbook
        </Button>
      }
    >
      <Show when={api.loaded(playbooks)}>
        {(list) => (
          <Show
            when={list().length > 0}
            fallback={
              <Card
                icon="playbooks"
                title="No playbooks yet"
                detail="Make one, then pick it in Chat or on a workflow step."
              />
            }
          >
            <CategorySections items={list()}>
              {(playbook) => (
                <Card
                  icon="playbooks"
                  title={playbook.name}
                  detail={playbook.description}
                  actions={
                    <Button onClick={() => go({ to: "playbook", name: playbook.name })}>
                      Edit
                    </Button>
                  }
                >
                  <dl class="facts">
                    <dt>Tools</dt>
                    <dd>{plural(playbook.tools.length, "tool")}</dd>
                    <dt>Model</dt>
                    <dd>{playbook.model ?? "Any model"}</dd>
                  </dl>
                </Card>
              )}
            </CategorySections>
          </Show>
        )}
      </Show>
      <Show when={playbooks.error}>
        {(error) => (
          <Notice kind="error">
            Couldn't load the playbooks. {api.failureOf(error()).message}
          </Notice>
        )}
      </Show>
    </Page>
  );
}
