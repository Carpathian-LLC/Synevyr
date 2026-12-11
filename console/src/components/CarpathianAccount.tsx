import { Show, createMemo, createResource, createSignal, onCleanup } from "solid-js";

import * as api from "../api";
import { LIVE_MS, every, useNav } from "../nav";
import { ago, nowSeconds, plural } from "../text";
import { Button } from "./Button";
import { Card, Row, RowList, SettingRow } from "./Card";
import { Notice } from "./Notice";
import { Swap } from "./Swap";

const SIGNED_OUT =
  "Sign in to apply for Carpathian's access levels. Your browser opens Carpathian's sign-in page, so Synevyr never sees your password.";
const SIGNED_IN = "Synevyr keeps your sign-in in this computer's keychain.";
const WAITING = "Finish signing in in your browser. Synevyr waits here until you do.";
const SIGN_IN_UNDER_SETTINGS = "You're signed out. Sign in under Settings to apply for a level.";

const held = (levels: api.Level[]) =>
  levels
    .filter((level) => level.open || level.status === "approved")
    .sort((above, below) => below.rank - above.rank)[0];

function contentLine(status: api.ContentStatus): string {
  switch (status.state) {
    case "downloading":
      return "Downloading content.";
    case "up_to_date": {
      const kept = `${plural(status.playbooks, "playbook")} and ${plural(status.skills, "skill")}`;
      const checked = ago(status.checked_at, nowSeconds()).toLowerCase();
      return `Up to date with ${kept}. Checked ${checked}.`;
    }
    case "failed":
      return `Couldn't download content. ${status.problem}`;
    case "not_downloaded":
      return "Not downloaded yet.";
  }
}

export function SignInUnderSettings() {
  const go = useNav();
  const [status] = createResource(api.accountStatus);
  return (
    <Show when={api.loaded(status)?.signed_in === false}>
      <Card
        icon="account"
        title="Carpathian Account"
        detail={SIGN_IN_UNDER_SETTINGS}
        actions={
          <Button kind="primary" onClick={() => go({ to: "settings" })}>
            Open Settings
          </Button>
        }
      />
    </Show>
  );
}

export function CarpathianAccount() {
  const [status, { mutate }] = createResource(api.accountStatus);
  const [request, setRequest] = createSignal<string>();
  const [failure, setFailure] = createSignal<string>();
  const account = () => api.loaded(status)?.account;
  const [access] = createResource(account, () => api.access());
  const level = () => held(api.loaded(access)?.levels ?? []);
  const [content, { mutate: showContent, refetch: recheck }] = createResource(account, () =>
    api.contentStatus(),
  );
  const known = createMemo<api.ContentStatus | undefined>(
    (last) => api.loaded(content) ?? last,
    undefined,
  );
  every(LIVE_MS, () => {
    void recheck();
  });

  const cancel = () => {
    const id = request();
    if (id) void api.cancel(id);
  };
  onCleanup(cancel);

  const signIn = async () => {
    if (request() !== undefined) return;
    const id = crypto.randomUUID();
    setRequest(id);
    setFailure();
    try {
      mutate({ signed_in: true, account: await api.signIn(id) });
    } catch (error) {
      const why = api.failureOf(error);
      if (why.code !== api.CANCELLED) setFailure(why.message);
    } finally {
      setRequest();
    }
  };

  const signOut = async () => {
    setFailure();
    try {
      await api.signOut();
      mutate({ signed_in: false });
    } catch (error) {
      setFailure(api.failureOf(error).message);
    }
  };

  const check = async () => {
    setFailure();
    try {
      showContent(await api.checkContent());
    } catch (error) {
      setFailure(api.failureOf(error).message);
    }
  };

  const signUp = async () => {
    setFailure();
    try {
      await api.openCarpathianSignUp();
    } catch (error) {
      setFailure(api.failureOf(error).message);
    }
  };

  const detail = () => {
    if (request() !== undefined) return WAITING;
    if (account()) return SIGNED_IN;
    return (
      <>
        {SIGNED_OUT} No account yet?{" "}
        <a
          href={api.CARPATHIAN_SIGN_UP}
          onClick={(event) => {
            event.preventDefault();
            void signUp();
          }}
        >
          Create Account
        </a>
      </>
    );
  };

  return (
    <Card
      icon="account"
      title="Carpathian Account"
      detail={detail()}
      actions={
        <Show when={status.state !== "pending" && status.state !== "unresolved"}>
          <Swap
            when={request() !== undefined}
            fallback={
              <Show
                when={account()}
                fallback={
                  <Button kind="primary" onClick={() => void signIn()}>
                    Sign In
                  </Button>
                }
              >
                <Button onClick={() => void signOut()}>Sign Out</Button>
              </Show>
            }
          >
            <Button onClick={cancel}>Cancel</Button>
          </Swap>
        </Show>
      }
    >
      <Show when={account()}>
        {(found) => (
          <RowList>
            <SettingRow name="Name">{found().name}</SettingRow>
            <SettingRow name="Email">{found().email}</SettingRow>
            <Show when={level()}>
              {(top) => <SettingRow name="Level">{top().name}</SettingRow>}
            </Show>
            <Show when={known()}>
              {(status) => (
                <Row
                  title="Content"
                  detail={contentLine(status())}
                  trail={<Button onClick={() => void check()}>Check Now</Button>}
                />
              )}
            </Show>
          </RowList>
        )}
      </Show>
      <Show when={account() ? access.error : undefined}>
        {(error) => (
          <Notice kind="error">
            {api.failureLine("Couldn't check your access level.", error())}
          </Notice>
        )}
      </Show>
      <Show when={status.error}>
        {(error) => (
          <Notice kind="error">
            Couldn't check your Carpathian account. {api.failureOf(error()).message}
          </Notice>
        )}
      </Show>
      <Show when={failure()}>{(message) => <Notice kind="error">{message()}</Notice>}</Show>
    </Card>
  );
}
