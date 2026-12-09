import { For, Match, Show, Switch, createSignal, onCleanup, untrack } from "solid-js";

import * as api from "../api";
import { Button } from "../components/Button";
import { Card, Row, RowList } from "../components/Card";
import { DeleteCard } from "../components/DeleteCard";
import { Notice } from "../components/Notice";
import { Page } from "../components/Page";
import { Pill } from "../components/Pill";
import { Revealed } from "../components/Revealed";
import { Stages } from "../components/Stages";
import { Tabs } from "../components/Stat";
import { Swap } from "../components/Swap";
import { KINDS, STAGES, lastFailure, stageAt } from "../integrations";
import { useNav } from "../nav";
import { revealedText } from "../text";
import { plainLine } from "../tools";
import { IntegrationFacts } from "./Integrations";

type Tab = "tools" | "server";

export function IntegrationView(props: { integration: api.Integration }) {
  const go = useNav();
  const [integration, setIntegration] = createSignal(untrack(() => props.integration));
  const [tab, setTab] = createSignal<Tab>("tools");
  const [request, setRequest] = createSignal<string>();
  const [stage, setStage] = createSignal<api.IntegrationStage>();
  const [failure, setFailure] = createSignal<string>();
  const name = () => integration().name;

  const cancel = () => {
    const id = request();
    if (id) void api.cancel(id);
  };
  onCleanup(cancel);

  const refresh = async () => {
    if (request() !== undefined) return;
    const id = crypto.randomUUID();
    setStage();
    setRequest(id);
    setFailure();
    try {
      setIntegration(await api.refreshIntegration(id, name(), (next) => setStage(next)));
    } catch (error) {
      const why = api.failureOf(error);
      if (why.code !== api.CANCELLED) setFailure(`Couldn't refresh ${name()}. ${why.message}`);
    } finally {
      setRequest();
    }
  };

  const remove = async () => {
    setFailure();
    try {
      await api.removeIntegration(name());
      go({ to: "integrations" });
    } catch (error) {
      setFailure(`Couldn't remove ${name()}. ${api.failureOf(error).message}`);
    }
  };

  const tabs = () => [
    { key: "tools" as const, label: "Tools", count: integration().tools.length },
    { key: "server" as const, label: "Server" },
  ];

  return (
    <Page
      title={<Revealed text={name()} />}
      lead={
        <>
          {KINDS[integration().kind].label}: <Revealed text={integration().display} />.
        </>
      }
      actions={
        <Button icon="back" onClick={() => go({ to: "integrations" })}>
          Back
        </Button>
      }
    >
      <Show
        when={failure()}
        fallback={
          <Show when={request() === undefined && integration().last_error}>
            {(error) => (
              <Notice kind="error">
                <Revealed text={lastFailure(error())} />
              </Notice>
            )}
          </Show>
        }
      >
        {(message) => (
          <Notice kind="error">
            <Revealed text={message()} />
          </Notice>
        )}
      </Show>
      <Tabs tabs={tabs()} current={tab()} onSelect={setTab} />
      <Switch>
        <Match when={tab() === "tools"}>
          <ToolsCard tools={integration().tools} onToolkit={() => go({ to: "toolkit" })} />
        </Match>
        <Match when={tab() === "server"}>
          <Card
            title="Server"
            detail="Refresh connects to it again and takes the tools it offers now."
            actions={
              <Swap
                when={request() !== undefined}
                fallback={<Button onClick={() => void refresh()}>Refresh</Button>}
              >
                <Button kind="secondary" onClick={cancel}>
                  Cancel
                </Button>
              </Swap>
            }
          >
            <IntegrationFacts integration={integration()} />
            <Show when={request()}>
              <Stages
                label={revealedText(`Refreshing ${name()}`)}
                stages={STAGES}
                at={stageAt(stage())}
              />
            </Show>
          </Card>
          <DeleteCard
            thing="Integration"
            detail="Its tools leave the Toolkit. While a playbook offers one of them, the integration stays."
            held={request() === undefined ? undefined : "Delete waits until the refresh ends."}
            onDelete={remove}
          />
        </Match>
      </Switch>
    </Page>
  );
}

function ToolsCard(props: { tools: api.Tool[]; onToolkit: () => void }) {
  return (
    <Show
      when={props.tools.length > 0}
      fallback={
        <Card
          icon="toolkit"
          title="No tools yet"
          detail="Its server offered none when it last connected. Refresh it on the Server tab to ask again."
        />
      }
    >
      <Card
        title="Tools"
        detail="Change a tool's grade in the Toolkit."
        actions={<Button onClick={() => props.onToolkit()}>Open Toolkit</Button>}
      >
        <RowList>
          <For each={props.tools}>
            {(tool) => (
              <Row
                title={<Revealed text={tool.name} />}
                detail={<Revealed text={plainLine(tool)} />}
                trail={<Pill>{tool.grade}</Pill>}
              />
            )}
          </For>
        </RowList>
      </Card>
    </Show>
  );
}
