import { Show, createSignal } from "solid-js";

import { Button } from "../components/Button";
import { Card } from "../components/Card";
import { Page } from "../components/Page";
import { NewWorkspace } from "../components/WorkspaceSwitcher";

export function NoWorkspace() {
  const [creating, setCreating] = createSignal(false);
  return (
    <Page
      title="Make a Workspace"
      lead="A workspace holds one project: its chats, files, playbooks and memories."
    >
      <Card
        icon="workspaces"
        title="No workspaces yet"
        detail="Make one to start chatting and running playbooks."
        actions={
          <Button kind="primary" icon="plus" onClick={() => setCreating(true)}>
            New Workspace
          </Button>
        }
      />
      <Show when={creating()}>
        <NewWorkspace onClose={() => setCreating(false)} />
      </Show>
    </Page>
  );
}
