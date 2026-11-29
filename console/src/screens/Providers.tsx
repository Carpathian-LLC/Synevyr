import { For, Show, createEffect, createResource, createSignal } from "solid-js";

import * as api from "../api";
import { Button } from "../components/Button";
import { Card, CardList } from "../components/Card";
import { SelectField, TextField } from "../components/Field";
import { Notice } from "../components/Notice";
import { Pill } from "../components/Pill";
import { plural } from "../text";

export function Providers() {
  const [platforms] = createResource(api.catalog);
  const [connected, { refetch }] = createResource(api.providers);

  return (
    <div class="card-list">
      <Show when={api.loaded(platforms)}>
        {(list) => <ConnectForm platforms={list()} onConnected={() => void refetch()} />}
      </Show>
      <Show when={api.loaded(connected)}>
        {(list) => (
          <CardList>
            <For each={list()}>
              {(provider) => <ProviderCard provider={provider} onRemoved={() => void refetch()} />}
            </For>
          </CardList>
        )}
      </Show>
      <Show when={connected.error ?? platforms.error}>
        {(error) => <Notice kind="error">{api.failureOf(error()).message}</Notice>}
      </Show>
    </div>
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
  const [failure, setFailure] = createSignal<string>();
  const [added, setAdded] = createSignal<api.Provider>();

  createEffect(() => {
    const first = props.platforms[0];
    if (platformId() === "" && first) setPlatformId(first.id);
  });

  const platform = () => props.platforms.find((p) => p.id === platformId());
  const optional = (value: string) => (value.trim() === "" ? undefined : value.trim());

  const connect = async () => {
    setBusy(true);
    setFailure();
    setAdded();
    try {
      const provider: api.NewProvider = { catalog: platformId() };
      const chosenName = optional(name());
      const chosenAddress = optional(address());
      const chosenKey = optional(key());
      if (chosenName) provider.name = chosenName;
      if (chosenAddress) provider.baseUrl = chosenAddress;
      if (chosenKey) provider.apiKey = chosenKey;
      setAdded(await api.addProvider(provider));
      setName("");
      setAddress("");
      setKey("");
      props.onConnected();
    } catch (error) {
      setFailure(api.failureOf(error).message);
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
          onChange={setPlatformId}
        />
        <TextField
          label="Address"
          value={address()}
          onInput={setAddress}
          placeholder={platform()?.base_url || "https://..."}
          hint={
            platform()?.base_url
              ? "Leave blank to use the default."
              : "This platform needs an address."
          }
        />
        <TextField
          label={platform()?.needs_key ? "API key" : "API key (optional)"}
          secret
          value={key()}
          onInput={setKey}
        />
        <TextField
          label="Name (optional)"
          value={name()}
          onInput={setName}
          placeholder={platformId()}
          hint="Only needed for a second account on the same platform."
        />
        <div class="row">
          <Button kind="primary" disabled={busy()} onClick={() => void connect()}>
            Connect
          </Button>
        </div>
        <Show when={failure()}>{(message) => <Notice kind="error">{message()}</Notice>}</Show>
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
  onRemoved: () => void;
}

function ProviderCard(props: ProviderCardProps) {
  const [confirming, setConfirming] = createSignal(false);
  const [failure, setFailure] = createSignal<string>();

  const remove = async () => {
    try {
      await api.removeProvider(props.provider.name);
      props.onRemoved();
    } catch (error) {
      setFailure(api.failureOf(error).message);
    }
  };

  return (
    <Card
      title={props.provider.name}
      detail={`${props.provider.catalog}, ${props.provider.base_url}`}
      actions={
        <Show
          when={confirming()}
          fallback={<Button onClick={() => setConfirming(true)}>Disconnect</Button>}
        >
          <div class="row">
            <Button onClick={() => setConfirming(false)}>Cancel</Button>
            <Button kind="danger" onClick={() => void remove()}>
              Disconnect and delete key
            </Button>
          </div>
        </Show>
      }
    >
      <div class="row">
        <Pill>{plural(props.provider.models.length, "model")}</Pill>
      </div>
      <Show when={failure()}>{(message) => <Notice kind="error">{message()}</Notice>}</Show>
    </Card>
  );
}
