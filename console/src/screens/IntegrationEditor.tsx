import { Show, createSignal, onCleanup } from "solid-js";

import * as api from "../api";
import { Button } from "../components/Button";
import { Card } from "../components/Card";
import { type Pair, PairsField, SelectField, TextField } from "../components/Field";
import { Notice } from "../components/Notice";
import { Opened } from "../components/Opened";
import { Page } from "../components/Page";
import { Stages } from "../components/Stages";
import { type FormFailure, createFormFailure } from "../failure";
import { KINDS, STAGES, stageAt } from "../integrations";
import { useNav } from "../nav";
import { IntegrationView } from "./IntegrationView";

const NAME = "/name";
const COMMAND = "/server/command";
const ENV = "/server/env";
const ADDRESS = "/server/url";
const KEY = "/server/key";

const KIND_CHOICES = (["stdio", "http"] as const).map((kind) => ({
  value: kind,
  label: KINDS[kind].label,
}));

export function IntegrationEditor(props: { name: string | null }) {
  return (
    <Opened
      name={props.name}
      kind="Integration"
      back={{ to: "integrations" }}
      list={api.integrations}
    >
      {(original) => (original ? <IntegrationView integration={original} /> : <NewIntegration />)}
    </Opened>
  );
}

const lines = (text: string) =>
  text
    .split("\n")
    .map((line) => line.trim())
    .filter((line) => line !== "");

const variableAt = (name: string) =>
  `${ENV}/${name.trim().replaceAll("~", "~0").replaceAll("/", "~1")}`;

const variables = (pairs: Pair[]): api.Variable[] =>
  pairs
    .map((pair) => ({ name: pair.name.trim(), value: pair.value }))
    .filter((pair) => pair.name !== "" || pair.value !== "")
    .map((pair) => ({ name: pair.name, value: pair.value === "" ? null : pair.value }));

function NewIntegration() {
  const go = useNav();
  const [name, setName] = createSignal("");
  const [kind, setKind] = createSignal<api.IntegrationKind>("stdio");
  const [program, setProgram] = createSignal("");
  const [args, setArgs] = createSignal("");
  const [pairs, setPairs] = createSignal<Pair[]>([]);
  const [address, setAddress] = createSignal("");
  const [key, setKey] = createSignal("");
  const [request, setRequest] = createSignal<string>();
  const [stage, setStage] = createSignal<api.IntegrationStage>();
  const failure = createFormFailure(() =>
    kind() === "stdio"
      ? [NAME, COMMAND, ENV, ...pairs().map((pair) => variableAt(pair.name))]
      : [NAME, ADDRESS, KEY],
  );

  const typed = (field: string, set: (value: string) => void) => (value: string) => {
    set(value);
    failure.clearAt(field);
  };
  const chooseKind = (value: string) => {
    if (value !== "stdio" && value !== "http") return;
    setKind(value);
    failure.clear();
  };
  const server = (): api.NewServer =>
    kind() === "stdio"
      ? { kind: "stdio", command: program().trim(), args: lines(args()), env: variables(pairs()) }
      : { kind: "http", url: address().trim(), key: key() === "" ? null : key() };

  const cancel = () => {
    const id = request();
    if (id) void api.cancel(id);
  };
  let left = false;
  onCleanup(() => {
    left = true;
    cancel();
  });

  const add = async () => {
    if (request() !== undefined) return;
    const id = crypto.randomUUID();
    setStage();
    setRequest(id);
    failure.clear();
    try {
      await api.addIntegration(id, { name: name(), server: server() }, (next) => setStage(next));
      setRequest();
      if (!left) go({ to: "integrations" });
    } catch (error) {
      setRequest();
      if (api.failureOf(error).code !== api.CANCELLED) failure.fail(error);
    }
  };

  return (
    <Page
      title="New Integration"
      lead="Connect an MCP server. Nothing is kept until it lists its tools."
      actions={
        <>
          <Button icon="back" onClick={() => go({ to: "integrations" })}>
            Back
          </Button>
          <Button
            kind={request() ? "secondary" : "primary"}
            onClick={() => (request() ? cancel() : void add())}
          >
            {request() ? "Cancel" : "Add"}
          </Button>
        </>
      }
    >
      <Show when={failure.banner()}>
        {(message) => <Notice kind="error">Couldn't add the integration. {message()}</Notice>}
      </Show>
      <Card>
        <div class="form">
          <div class="form-pair">
            <TextField
              label="Name"
              value={name()}
              onInput={typed(NAME, setName)}
              placeholder="tracker"
              hint="Lowercase letters, digits and dashes. Its tools are named after it."
              error={failure.errorAt(NAME)}
            />
            <SelectField
              label="Server"
              value={kind()}
              choices={KIND_CHOICES}
              onChange={chooseKind}
            />
          </div>
          <Show
            when={kind() === "stdio"}
            fallback={
              <>
                <TextField
                  label="Address"
                  value={address()}
                  onInput={typed(ADDRESS, setAddress)}
                  placeholder="https://mcp.example.com/mcp"
                  error={failure.errorAt(ADDRESS)}
                />
                <TextField
                  label="Key (optional)"
                  secret
                  value={key()}
                  onInput={typed(KEY, setKey)}
                  hint="Sent as a bearer token. Kept in your system keychain."
                  error={failure.errorAt(KEY)}
                />
              </>
            }
          >
            <ProgramField value={program()} failure={failure} onChange={setProgram} />
            <TextField
              label="Arguments (optional)"
              multiline
              value={args()}
              onInput={setArgs}
              placeholder={"-y\n@acme/tracker-mcp"}
              hint="One per line, in order."
            />
            <PairsField
              label="Variables (optional)"
              one="Variable"
              pairs={pairs()}
              secret
              namePlaceholder="TRACKER_TOKEN"
              valuePlaceholder="Your shell's value"
              hint="Values the program reads, such as a token. Leave a value blank to use the one your shell has. Kept in your system keychain."
              error={failure.errorAt(ENV)}
              errorFor={(variable) => failure.errorAt(variableAt(variable))}
              onChange={(next) => {
                setPairs(next);
                failure.clearAt(ENV);
                failure.clearInside(ENV);
              }}
            />
          </Show>
        </div>
        <Show when={request()}>
          <Stages label={`Adding ${name()}`} stages={STAGES} at={stageAt(stage())} />
        </Show>
      </Card>
    </Page>
  );
}

interface ProgramFieldProps {
  value: string;
  failure: FormFailure;
  onChange: (program: string) => void;
}

function ProgramField(props: ProgramFieldProps) {
  const choose = async () => {
    try {
      const picked = await api.pickProgram();
      if (picked === null) return;
      props.onChange(picked);
      props.failure.clearAt(COMMAND);
    } catch (error) {
      props.failure.fail(error);
    }
  };
  return (
    <>
      <TextField
        label="Program"
        value={props.value}
        onInput={(value) => {
          props.onChange(value);
          props.failure.clearAt(COMMAND);
        }}
        placeholder="npx"
        hint="Its full path, or a name your terminal finds, such as npx."
        error={props.failure.errorAt(COMMAND)}
      />
      <div class="row">
        <Button onClick={() => void choose()}>Choose File</Button>
      </div>
    </>
  );
}
