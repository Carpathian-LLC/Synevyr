import { Show, createResource, createSignal, onCleanup } from "solid-js";

import * as api from "../api";
import { useNav } from "../nav";
import { Button } from "./Button";
import { Card, RowList, SettingRow } from "./Card";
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

  const detail = () => {
    if (request() !== undefined) return WAITING;
    return account() ? SIGNED_IN : SIGNED_OUT;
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
          </RowList>
        )}
      </Show>
      <Show when={account() ? access.error : undefined}>
        {(error) => (
          <Notice kind="error">
            Couldn't check your access level. {api.failureOf(error()).message}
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
