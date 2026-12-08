import { For, Show, createEffect, createResource, createSignal } from "solid-js";

import * as api from "../api";
import { Button } from "../components/Button";
import { Card, CardList } from "../components/Card";
import { Confirm } from "../components/Confirm";
import { SelectField, TextField } from "../components/Field";
import { Notice } from "../components/Notice";
import { Pill } from "../components/Pill";
import { createFormFailure } from "../failure";
import { passFocus } from "../focus";
import { plural } from "../text";

const PLATFORM = "/catalog";
const ADDRESS = "/base_url";
const KEY = "/api_key";
const NAME = "/name";
const FIELDS = [PLATFORM, ADDRESS, KEY, NAME];

export function Providers() {
  const [platforms] = createResource(api.catalog);
  const [connected, { refetch }] = createResource(api.providers, {
    storage: api.reconcileBy<api.Provider[]>("name"),
  });

  return (
    <CardList>
      <Show when={api.loaded(platforms)}>
        {(list) => <ConnectForm platforms={list()} onConnected={() => void refetch()} />}
      </Show>
      <Show when={api.loaded(connected)}>
        {(list) => (
          <CardList>
            <For each={list()}>
              {(provider) => (
                <ProviderCard provider={provider} onRemoved={() => api.refreshed(refetch)} />
              )}
            </For>
          </CardList>
        )}
      </Show>
      <Show when={connected.error ?? platforms.error}>
        {(error) => <Notice kind="error">{api.failureOf(error()).message}</Notice>}
      </Show>
    </CardList>
  );
}

interface ConnectFormProps {
  platforms: api.Platform[];
  onConnected: () => void;
}

function ConnectForm(props: ConnectFormProps) {
  const [platformId, setPlatformId] = createSignal("");
  const [name, setName] = createSignal("");
  const [address, setAddress] = createSignal("");
  const [key, setKey] = createSignal("");
  const [busy, setBusy] = createSignal(false);
  const failure = createFormFailure(() => FIELDS);
  const [added, setAdded] = createSignal<api.Provider>();

  createEffect(() => {
    const first = props.platforms[0];
    if (platformId() === "" && first) setPlatformId(first.id);
  });

  const platform = () => props.platforms.find((p) => p.id === platformId());
  const optional = (value: string) => (value.trim() === "" ? undefined : value.trim());
  const edit = (field: string, set: (value: string) => void) => (value: string) => {
    set(value);
    failure.clearAt(field);
  };
  const choosePlatform = (id: string) => {
    setPlatformId(id);
    failure.clear();
  };

  const connect = async () => {
    setBusy(true);
    try {
      const provider: api.NewProvider = { catalog: platformId() };
      const chosenName = optional(name());
      const chosenAddress = optional(address());
      const chosenKey = optional(key());
      if (chosenName) provider.name = chosenName;
      if (chosenAddress) provider.baseUrl = chosenAddress;
      if (chosenKey) provider.apiKey = chosenKey;
      const connected = await api.addProvider(provider);
      failure.clear();
      setAdded(connected);
      setName("");
      setAddress("");
      setKey("");
      props.onConnected();
    } catch (error) {
      setAdded();
      failure.fail(error);
    } finally {
      setBusy(false);
    }
  };

  return (
    <Card title="Connect a Provider" detail="Nothing is saved until the platform answers.">
      <div class="form">
        <SelectField
          label="Platform"
          value={platformId()}
          choices={props.platforms.map((p) => ({ value: p.id, label: p.label }))}
          onChange={choosePlatform}
          error={failure.errorAt(PLATFORM)}
        />
        <TextField
          label="Address"
          value={address()}
          onInput={edit(ADDRESS, setAddress)}
          placeholder={platform()?.base_url || "https://..."}
          hint={
            platform()?.base_url
              ? "Leave blank to use the default."
              : "This platform needs an address."
          }
          error={failure.errorAt(ADDRESS)}
        />
        <TextField
          label={platform()?.needs_key ? "API key" : "API key (optional)"}
          secret
          value={key()}
          onInput={edit(KEY, setKey)}
          error={failure.errorAt(KEY)}
        />
        <TextField
          label="Name (optional)"
          value={name()}
          onInput={edit(NAME, setName)}
          placeholder={platformId()}
          hint="Only needed for a second account on the same platform."
          error={failure.errorAt(NAME)}
        />
        <div class="row">
          <Button kind="primary" disabled={busy()} onClick={() => void connect()}>
            Connect
          </Button>
        </div>
        <Show when={failure.banner()}>
          {(message) => <Notice kind="error">{message()}</Notice>}
        </Show>
        <Show when={added()}>
          {(provider) => (
            <Pill kind="success">
              Connected {provider().name}, {plural(provider().models.length, "model")}
            </Pill>
          )}
        </Show>
      </div>
    </Card>
  );
}

interface ProviderCardProps {
  provider: api.Provider;
  onRemoved: () => Promise<void>;
}

function ProviderCard(props: ProviderCardProps) {
  const [failure, setFailure] = createSignal<string>();

  let removing = false;
  const remove = async () => {
    if (removing) return;
    removing = true;
    const pass = passFocus("Disconnect");
    try {
      await api.removeProvider(props.provider.name);
      await props.onRemoved();
    } catch (error) {
      setFailure(api.failureOf(error).message);
    }
    removing = false;
    pass();
  };

  return (
    <Card
      title={props.provider.name}
      detail={`${props.provider.catalog}, ${props.provider.base_url}`}
      actions={
        <Confirm
          label="Disconnect"
          confirm="Disconnect and delete key"
          onConfirm={() => void remove()}
        />
      }
    >
      <div class="row">
        <Pill>{plural(props.provider.models.length, "model")}</Pill>
      </div>
      <Show when={failure()}>{(message) => <Notice kind="error">{message()}</Notice>}</Show>
    </Card>
  );
}
