import { Show, createResource, createSignal } from "solid-js";

import * as api from "../api";
import { Button } from "../components/Button";
import { Card, CardList } from "../components/Card";
import { SwitchField } from "../components/Field";
import { Notice } from "../components/Notice";
import { Page } from "../components/Page";
import { Pill } from "../components/Pill";
import { every } from "../nav";
import { duration } from "../text";

const REFRESH_MS = 5000;

function DesktopApp() {
  const [login, { mutate }] = createResource(api.opensAtLogin);
  const [saving, setSaving] = createSignal(false);
  const [failure, setFailure] = createSignal<string>();

  const changeLogin = async (open: boolean) => {
    mutate(open);
    setSaving(true);
    setFailure(undefined);
    try {
      await api.setOpensAtLogin(open);
    } catch (error) {
      mutate(!open);
      setFailure(api.failureOf(error).message);
    } finally {
      setSaving(false);
    }
  };

  const quit = async () => {
    try {
      await api.quit();
    } catch (error) {
      setFailure(api.failureOf(error).message);
    }
  };

  return (
    <Card
      icon="home"
      title="Desktop App"
      detail="Closing the window leaves Synevyr running in the menu bar or tray, so your agents can still reach it."
      actions={<Button onClick={() => void quit()}>Quit Synevyr</Button>}
    >
      <SwitchField
        label="Open at login"
        hint="Starts Synevyr in the background when you sign in to this computer."
        checked={login.error === undefined ? api.loaded(login) : false}
        disabled={saving() || login.error !== undefined}
        onChange={(open) => void changeLogin(open)}
      />
      <Show when={login.error}>
        {(error) => <Notice kind="error">{api.failureOf(error()).message}</Notice>}
      </Show>
      <Show when={failure()}>{(message) => <Notice kind="error">{message()}</Notice>}</Show>
    </Card>
  );
}

function Logs() {
  const [failure, setFailure] = createSignal<string>();

  const openFolder = async () => {
    setFailure(undefined);
    try {
      await api.openLogsFolder();
    } catch (error) {
      setFailure(api.failureOf(error).message);
    }
  };

  return (
    <Card
      icon="logs"
      title="Logs"
      detail="Two files on this computer, in the same folder. They never leave it."
      actions={<Button onClick={() => void openFolder()}>Open Folder</Button>}
    >
      <dl class="facts">
        <dt>Model log</dt>
        <dd>What each model was sent and what it replied, in model-calls.jsonl.</dd>
        <dt>Daemon log</dt>
        <dd>What went wrong inside Synevyr, in daemon.log.</dd>
      </dl>
      <Show when={failure()}>{(message) => <Notice kind="error">{message()}</Notice>}</Show>
    </Card>
  );
}

export function Settings() {
  const [status, { refetch }] = createResource(api.status);
  const [inside] = createResource(api.runsItsOwnDaemon);
  every(REFRESH_MS, () => void refetch());

  return (
    <Page
      title="Settings"
      lead="The background service that routes every request and runs every workflow."
    >
      <CardList>
        <DesktopApp />
        <Logs />
        <Show when={api.loaded(status)}>
          {(found) => (
            <Card
              icon="settings"
              title="Synevyr Service"
              actions={<Pill kind="success">Running</Pill>}
            >
              <dl class="facts">
                <dt>Runs</dt>
                <dd>
                  {api.loaded(inside)
                    ? "Inside this app. It keeps running after you close the window, until you quit Synevyr."
                    : "On its own. It keeps running after you quit Synevyr."}
                </dd>
                <dt>Version</dt>
                <dd>{found().daemon}</dd>
                <dt>Protocol</dt>
                <dd>
                  {found().protocol.major}.{found().protocol.minor}
                </dd>
                <dt>Up for</dt>
                <dd>{duration(found().uptime_seconds)}</dd>
                <dt>Providers</dt>
                <dd>{found().providers}</dd>
              </dl>
            </Card>
          )}
        </Show>
      </CardList>
      <Show when={status.error}>
        {(error) => <Notice kind="error">{api.failureOf(error()).message}</Notice>}
      </Show>
    </Page>
  );
}
