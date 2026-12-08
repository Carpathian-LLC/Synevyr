import { Match, Switch, createSignal } from "solid-js";

import { Page } from "../components/Page";
import { Tabs } from "../components/Stat";
import { Models } from "./Models";
import { Providers } from "./Providers";

type Tab = "providers" | "models";

const TABS: { key: Tab; label: string }[] = [
  { key: "providers", label: "Providers" },
  { key: "models", label: "Models" },
];

export function Connections() {
  const [tab, setTab] = createSignal<Tab>("providers");
  return (
    <Page
      title="Connections"
      lead="The AI platforms your workflows use. Keys are stored in your system keychain."
    >
      <Tabs tabs={TABS} current={tab()} onSelect={setTab} />
      <Switch>
        <Match when={tab() === "providers"}>
          <Providers />
        </Match>
        <Match when={tab() === "models"}>
          <Models />
        </Match>
      </Switch>
    </Page>
  );
}
