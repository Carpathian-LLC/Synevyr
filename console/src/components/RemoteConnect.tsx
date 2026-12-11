import { For, Show, createResource, createSignal, onCleanup } from "solid-js";

import * as api from "../api";
import carpathian from "../assets/carpathian.png";
import { LIVE_MS, every } from "../nav";
import { Button } from "./Button";
import { Card, Row, RowList, SettingRow } from "./Card";
import { Confirm } from "./Confirm";
import { SwitchInput } from "./Field";
import { Notice } from "./Notice";
import { Revealed } from "./Revealed";
import { Swap } from "./Swap";

const OFF = "Use this computer from carpathian.ai. It stays off until you turn it on.";
const ON = "Carpathian passes your messages along but can't read them.";
const WAITING = "Finish signing in in your browser. Synevyr waits here until you do.";
const REMOVED = "This computer was removed in Carpathian, so remote connect is off.";
const MODELS =
  "Adds Carpathian's models to your model list. Chats with them go to Carpathian, so they aren't end-to-end encrypted.";
const NO_BROWSERS = "Open Synevyr on carpathian.ai in a browser to pair it.";

export function RemoteConnect() {
  const [status, { mutate, refetch }] = createResource(api.remoteConnect, {
    storage: api.reconcileBy<api.RemoteConnect>("id"),
  });
  const [request, setRequest] = createSignal<string>();
  const [failure, setFailure] = createSignal<string>();
  const current = () => api.loaded(status);
  every(LIVE_MS, () => {
    void refetch();
  });

  const cancel = () => {
    const id = request();
    if (id) void api.cancel(id);
  };
  onCleanup(cancel);

  const act = async (change: () => Promise<api.RemoteConnect>) => {
    setFailure();
    try {
      mutate(await change());
      return true;
    } catch (error) {
      const why = api.failureOf(error);
      if (why.code !== api.CANCELLED) setFailure(why.message);
      return false;
    }
  };

  const turnOn = async () => {
    if (request() !== undefined) return;
    const id = crypto.randomUUID();
    setRequest(id);
    await act(() => api.turnOnRemoteConnect(id));
    setRequest();
  };

  const changeModels = async (on: boolean) => {
    const before = current();
    if (!before) return;
    mutate({ ...before, models: on });
    if (!(await act(() => api.carpathianModels(on)))) mutate({ ...before, models: !on });
  };

  const detail = () => {
    if (request() !== undefined) return WAITING;
    return current()?.on ? ON : OFF;
  };

  return (
    <>
      <Card
        logo={{ src: carpathian, name: "Carpathian" }}
        title="Remote Connect"
        detail={detail()}
        actions={
          <Show when={current()}>
            {(found) => (
              <Swap
                when={request() !== undefined}
                fallback={
                  <Show
                    when={found().on}
                    fallback={
                      <Button kind="primary" onClick={() => void turnOn()}>
                        Turn On
                      </Button>
                    }
                  >
                    <Confirm
                      label="Turn Off"
                      confirm="Turn Off and Unpair All"
                      onConfirm={() => void act(api.turnOffRemoteConnect)}
                    />
                  </Show>
                }
              >
                <Button onClick={cancel}>Cancel</Button>
              </Swap>
            )}
          </Show>
        }
      >
        <Show when={current()?.on ? current() : undefined}>
          {(found) => (
            <RowList>
              <SettingRow name="Organization">{found().organization ?? ""}</SettingRow>
              <SettingRow name="Status">{found().online ? "Online" : "Offline"}</SettingRow>
              <SettingRow
                name="Carpathian models"
                detail={MODELS}
                control={(ids) => (
                  <SwitchInput
                    id={ids.control}
                    labelledBy={ids.name}
                    describedBy={ids.detail}
                    checked={found().models}
                    onChange={(on) => void changeModels(on)}
                  />
                )}
              />
            </RowList>
          )}
        </Show>
        <Show when={current()?.removed}>
          <Notice kind="attention">{REMOVED}</Notice>
        </Show>
        <Show when={status.error}>
          {(error) => (
            <Notice kind="error">
              {api.failureLine("Couldn't check remote connect.", error())}
            </Notice>
          )}
        </Show>
        <Show when={failure()}>{(message) => <Notice kind="error">{message()}</Notice>}</Show>
      </Card>
      <Show when={current()?.on ? current() : undefined}>
        {(found) => <Browsers connect={found()} onDecide={(change) => void act(change)} />}
      </Show>
    </>
  );
}

function Browsers(props: {
  connect: api.RemoteConnect;
  onDecide: (change: () => Promise<api.RemoteConnect>) => void;
}) {
  return (
    <>
      <Show when={props.connect.pairings.length > 0}>
        <Card title="Pair a Browser" detail="Pair only if your browser shows the same code.">
          <RowList>
            <For each={props.connect.pairings}>
              {(pairing) => (
                <Row
                  title={<Revealed text={pairing.name} />}
                  detail={pairing.code ? `Code ${pairing.code}` : "Waiting for the code."}
                  trail={
                    <>
                      <Show when={pairing.code}>
                        <Button
                          kind="primary"
                          onClick={() =>
                            props.onDecide(() => api.decidePairing(pairing.pairing_id, true))
                          }
                        >
                          Pair
                        </Button>
                      </Show>
                      <Button
                        onClick={() =>
                          props.onDecide(() => api.decidePairing(pairing.pairing_id, false))
                        }
                      >
                        Decline
                      </Button>
                    </>
                  }
                />
              )}
            </For>
          </RowList>
        </Card>
      </Show>
      <Show
        when={props.connect.peers.length > 0}
        fallback={<Card title="No paired browsers yet" detail={NO_BROWSERS} />}
      >
        <Card title="Paired Browsers">
          <RowList>
            <For each={props.connect.peers}>
              {(peer) => (
                <Row
                  title={<Revealed text={peer.name} />}
                  trail={
                    <Button onClick={() => props.onDecide(() => api.unpairBrowser(peer.id))}>
                      Remove
                    </Button>
                  }
                />
              )}
            </For>
          </RowList>
        </Card>
      </Show>
    </>
  );
}
