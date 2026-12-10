import { Show, createResource, createSignal } from "solid-js";

import * as api from "../api";
import { Button } from "../components/Button";
import { Card, CardList, RowList, SettingRow } from "../components/Card";
import { CarpathianAccount } from "../components/CarpathianAccount";
import { SwitchInput } from "../components/Field";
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
      <RowList>
        <SettingRow
          name="Open at login"
          detail="Starts Synevyr in the background when you sign in to this computer."
          control={(ids) => (
            <SwitchInput
              id={ids.control}
              labelledBy={ids.name}
              describedBy={ids.detail}
              checked={login.error === undefined ? api.loaded(login) : false}
              disabled={saving() || login.error !== undefined}
              onChange={(open) => void changeLogin(open)}
            />
          )}
        />
      </RowList>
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
      <RowList>
        <SettingRow
          name="Model log"
          detail="What each model was sent and what it replied, in model-calls.jsonl."
        />
        <SettingRow name="Daemon log" detail="What went wrong inside Synevyr, in daemon.log." />
      </RowList>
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
        <CarpathianAccount />
        <Show when={api.loaded(status)}>
          {(found) => (
            <Card
              icon="settings"
              title="Synevyr Service"
              actions={<Pill kind="success">Running</Pill>}
            >
              <RowList>
                <SettingRow
                  name="Runs"
                  detail={
                    api.loaded(inside)
                      ? "It keeps running after you close the window, until you quit Synevyr."
                      : "It keeps running after you quit Synevyr."
                  }
                >
                  {api.loaded(inside) ? "Inside this app" : "On its own"}
                </SettingRow>
                <SettingRow name="Version">{found().daemon}</SettingRow>
                <SettingRow name="Protocol">
                  {`${found().protocol.major}.${found().protocol.minor}`}
                </SettingRow>
                <SettingRow name="Up for">{duration(found().uptime_seconds)}</SettingRow>
                <SettingRow name="Providers">{String(found().providers)}</SettingRow>
              </RowList>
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
