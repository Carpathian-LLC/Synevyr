import { Show, createSignal, untrack } from "solid-js";

import * as api from "../api";
import { Button } from "../components/Button";
import { Card } from "../components/Card";
import { SignInUnderSettings } from "../components/CarpathianAccount";
import { SwitchField, TextField } from "../components/Field";
import { Notice } from "../components/Notice";
import { Opened } from "../components/Opened";
import { Page } from "../components/Page";
import { Revealed } from "../components/Revealed";
import { createFormFailure } from "../failure";
import { useNav } from "../nav";
import { LevelFacts, LevelStatusPill, appliable } from "./Access";

const FIELDS = [
  "/organization",
  "/role",
  "/intended_use",
  "/scope",
  "/authorized_only",
  "/accepts_policy",
];

const STANDING: Record<api.LevelStatus, string> = {
  included: "You hold a higher level, and it includes this one.",
  not_requested: "You haven't applied for this level yet.",
  pending:
    "Carpathian is reviewing your application. Open this page again later to see its answer.",
  approved: "Carpathian approved your application, so its playbooks are open to you.",
  denied: "Carpathian denied your last application. You can apply again below.",
};

const OPEN = "Everyone holds this level, so it needs no application.";
const SENT =
  "Synevyr sends exactly this with your sign-in, so Carpathian knows who applied. Nothing else from this computer goes with it.";

const name = `in up to ${api.MAX_APPLICATION_NAME_CHARS} characters`;
const text = `in up to ${api.MAX_APPLICATION_TEXT_CHARS} characters`;

const levels = async () => (await api.access()).levels;

export function LevelPage(props: { id: string }) {
  return (
    <Opened
      name={props.id}
      kind="Access level"
      back={{ to: "access" }}
      list={levels}
      keyOf={(level) => level.id}
    >
      {(level) => <Show when={level}>{(found) => <Level level={found()} />}</Show>}
    </Opened>
  );
}

function Level(props: { level: api.Level }) {
  const go = useNav();
  const [level, setLevel] = createSignal(untrack(() => props.level));

  return (
    <Page
      title={<Revealed text={level().name} />}
      lead={<Revealed text={level().description} />}
      actions={
        <Button icon="back" onClick={() => go({ to: "access" })}>
          Back
        </Button>
      }
    >
      <SignInUnderSettings />
      <Card
        icon="lock"
        title="Where You Stand"
        detail={level().open ? OPEN : STANDING[level().status]}
        actions={<LevelStatusPill level={level()} />}
      >
        <LevelFacts level={level()} />
      </Card>
      <Show when={appliable(level())}>
        <Application level={level()} onSent={setLevel} />
      </Show>
    </Page>
  );
}

function Application(props: { level: api.Level; onSent: (level: api.Level) => void }) {
  const [organization, setOrganization] = createSignal("");
  const [role, setRole] = createSignal("");
  const [intendedUse, setIntendedUse] = createSignal("");
  const [scope, setScope] = createSignal("");
  const [authorizedOnly, setAuthorizedOnly] = createSignal(false);
  const [acceptsPolicy, setAcceptsPolicy] = createSignal(false);
  const [sending, setSending] = createSignal(false);
  const [unopened, setUnopened] = createSignal<string>();
  const failure = createFormFailure(() => FIELDS);

  const application = (): api.Application => ({
    level: props.level.id,
    organization: organization().trim(),
    role: role().trim(),
    intended_use: intendedUse().trim(),
    scope: scope().trim(),
    authorized_only: authorizedOnly(),
    accepts_policy: acceptsPolicy(),
  });

  const changed =
    <T,>(field: string, set: (value: T) => void) =>
    (value: T) => {
      failure.clearAt(field);
      set(value);
    };

  const send = async () => {
    if (sending()) return;
    setSending(true);
    failure.clear();
    try {
      props.onSent(await api.applyForLevel(application()));
    } catch (error) {
      failure.fail(error);
    } finally {
      setSending(false);
    }
  };

  const openPolicy = async () => {
    setUnopened();
    try {
      await api.openAcceptableUsePolicy();
    } catch (error) {
      setUnopened(api.failureOf(error).message);
    }
  };

  const shown = (value: string) => <Revealed text={value === "" ? "Empty" : value} />;
  const yes = (value: boolean) => (value ? "Yes" : "No");

  return (
    <>
      <Show when={failure.banner()}>{(message) => <Notice kind="error">{message()}</Notice>}</Show>
      <Card
        title="Your Application"
        detail={
          <>
            Carpathian reviews each application. Read its{" "}
            <a
              href={api.ACCEPTABLE_USE_POLICY}
              onClick={(event) => {
                event.preventDefault();
                void openPolicy();
              }}
            >
              Acceptable Use Policy
            </a>{" "}
            before you send one.
          </>
        }
      >
        <Show when={unopened()}>{(message) => <Notice kind="error">{message()}</Notice>}</Show>
        <div class="form-pair">
          <TextField
            label="Organization"
            value={organization()}
            onInput={changed("/organization", setOrganization)}
            hint={`The company or group you work for, ${name}.`}
            error={failure.errorAt("/organization")}
          />
          <TextField
            label="Role"
            value={role()}
            onInput={changed("/role", setRole)}
            hint={`Your role there, such as Security engineer, ${name}.`}
            error={failure.errorAt("/role")}
          />
        </div>
        <TextField
          label="Intended use"
          multiline
          value={intendedUse()}
          onInput={changed("/intended_use", setIntendedUse)}
          hint={`What you'll use this level's playbooks for, ${text}.`}
          error={failure.errorAt("/intended_use")}
        />
        <TextField
          label="Scope"
          multiline
          value={scope()}
          onInput={changed("/scope", setScope)}
          hint={`The systems and networks you'll point them at, ${text}.`}
          error={failure.errorAt("/scope")}
        />
        <SwitchField
          label="I'll use it only on systems I own or have permission to test"
          hint="Carpathian grants a level for authorized work only."
          checked={authorizedOnly()}
          onChange={changed("/authorized_only", setAuthorizedOnly)}
          error={failure.errorAt("/authorized_only")}
        />
        <SwitchField
          label="I accept Carpathian's Acceptable Use Policy"
          hint="The link above opens it in your browser."
          checked={acceptsPolicy()}
          onChange={changed("/accepts_policy", setAcceptsPolicy)}
          error={failure.errorAt("/accepts_policy")}
        />
      </Card>
      <Card
        title="What Carpathian Receives"
        detail={SENT}
        actions={
          <Button kind="primary" disabled={sending()} onClick={() => void send()}>
            Send Application
          </Button>
        }
      >
        <dl class="facts">
          <dt>Level</dt>
          <dd>{shown(application().level)}</dd>
          <dt>Organization</dt>
          <dd>{shown(application().organization)}</dd>
          <dt>Role</dt>
          <dd>{shown(application().role)}</dd>
          <dt>Intended use</dt>
          <dd class="facts-text">{shown(application().intended_use)}</dd>
          <dt>Scope</dt>
          <dd class="facts-text">{shown(application().scope)}</dd>
          <dt>Authorized work only</dt>
          <dd>{yes(application().authorized_only)}</dd>
          <dt>Accepts the policy</dt>
          <dd>{yes(application().accepts_policy)}</dd>
        </dl>
      </Card>
    </>
  );
}
