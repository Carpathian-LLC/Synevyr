import { Show, createResource, createSignal, untrack } from "solid-js";

import * as api from "../api";
import { AccessLock } from "../components/AccessLock";
import { Button } from "../components/Button";
import { Card } from "../components/Card";
import { CategorySections } from "../components/Categories";
import { NameDialog } from "../components/NameDialog";
import { Notice } from "../components/Notice";
import { Page } from "../components/Page";
import { Pill } from "../components/Pill";
import { useNav } from "../nav";
import { plural } from "../text";
import { useWorkspaces } from "../workspace";

export type PlaybookScope = "workspace" | "library";

const PAGES = {
  workspace: {
    title: "Playbooks",
    lead: "The playbooks you use in this workspace.",
    empty: "Make one, or add one from the Playbook Library.",
  },
  library: {
    title: "Playbook Library",
    lead: "Playbooks you can add to any workspace.",
    empty: "Make one, or add one from a workspace.",
  },
};

interface Copying {
  from: api.Playbook;
  to: api.Workspace | null;
}

export function unusedName(wanted: string, taken: readonly string[]): string {
  let name = wanted;
  for (let count = 2; taken.includes(name); count += 1) name = `${wanted} ${count}`;
  return name;
}

export interface PlaybooksProps {
  scope: PlaybookScope;
}

export function Playbooks(props: PlaybooksProps) {
  const scope = untrack(() => props.scope);
  const page = PAGES[scope];
  const go = useNav();
  const choice = useWorkspaces();
  const [playbooks, { refetch }] = createResource(api.playbooks);
  const [copying, setCopying] = createSignal<Copying>();
  const [problem, setProblem] = createSignal<string>();
  const current = () => choice?.current();
  const all = () => api.loaded(playbooks);
  const owner = () => (scope === "library" ? null : (current()?.id ?? -1));
  const shown = (listed: api.Playbook[]) =>
    listed.filter((playbook) => (playbook.workspace ?? null) === owner());
  const copyIn = (library: api.Playbook) =>
    (all() ?? []).find(
      (playbook) => playbook.copied_from === library.name && playbook.workspace === current()?.id,
    );
  const inLibrary = (playbook: api.Playbook) =>
    (all() ?? []).some((other) => other.workspace == null && other.name === playbook.copied_from);

  const startName = (copy: Copying) => {
    const taken = (all() ?? []).map((playbook) => playbook.name);
    const suffix = ` for ${current()?.name ?? ""}`;
    const plain = copy.from.name.endsWith(suffix)
      ? copy.from.name.slice(0, -suffix.length)
      : copy.from.name;
    return unusedName(copy.to ? `${copy.from.name}${suffix}` : plain, taken);
  };
  const copyTo = async (copy: Copying, name: string) => {
    await api.copyPlaybook(copy.from.name, copy.to?.id ?? null, name);
    await api.refreshed(refetch);
  };
  const update = async (playbook: api.Playbook) => {
    setProblem();
    try {
      await api.updatePlaybook(playbook.name);
    } catch (error) {
      setProblem(`Couldn't update ${playbook.name}. ${api.failureOf(error).message}`);
    }
    await api.refreshed(refetch);
  };

  return (
    <Page
      title={page.title}
      lead={page.lead}
      actions={
        <Button
          kind="primary"
          icon="plus"
          onClick={() => go({ to: "playbook", name: null, library: scope === "library" })}
        >
          New Playbook
        </Button>
      }
    >
      <Show when={problem()}>{(message) => <Notice kind="error">{message()}</Notice>}</Show>
      <Show when={all()}>
        {(listed) => (
          <Show
            when={shown(listed()).length > 0}
            fallback={<Card icon="playbooks" title="No playbooks yet" detail={page.empty} />}
          >
            <CategorySections items={shown(listed())} filter="playbooks">
              {(playbook) => (
                <Card
                  icon="playbooks"
                  title={playbook.name}
                  detail={placeOf(playbook, scope === "library" ? copyIn(playbook) : undefined)}
                  actions={
                    <div class="row">
                      <span class="card-detail">{plural(playbook.plays.length, "Play")}</span>
                      <Show
                        when={!playbook.carpathian_level}
                        fallback={<Pill>From Carpathian</Pill>}
                      >
                        <Button
                          onClick={() =>
                            go({
                              to: "playbook",
                              name: playbook.name,
                              library: scope === "library",
                            })
                          }
                        >
                          Edit
                        </Button>
                      </Show>
                      <Show
                        when={
                          scope === "library" &&
                          current() &&
                          playbook.gate?.granted !== false &&
                          !copyIn(playbook)
                        }
                      >
                        <Button
                          onClick={() => setCopying({ from: playbook, to: current() ?? null })}
                        >
                          Add to This Workspace
                        </Button>
                      </Show>
                      <Show when={scope === "workspace" && !inLibrary(playbook)}>
                        <Button onClick={() => setCopying({ from: playbook, to: null })}>
                          Add to Playbook Library
                        </Button>
                      </Show>
                    </div>
                  }
                >
                  <AccessLock gate={playbook.gate} />
                  <Show when={playbook.behind && playbook.copied_from}>
                    {(source) => (
                      <div class="row spread">
                        <span>{source()} in the Playbook Library changed since you added it.</span>
                        <Button onClick={() => void update(playbook)}>Update</Button>
                      </div>
                    )}
                  </Show>
                </Card>
              )}
            </CategorySections>
          </Show>
        )}
      </Show>
      <Show when={playbooks.error}>
        {(error) => (
          <Notice kind="error">
            Couldn't load the playbooks. {api.failureOf(error()).message}
          </Notice>
        )}
      </Show>
      <Show when={copying()} keyed>
        {(copy) => (
          <NameDialog
            title={copy.to ? "Add to This Workspace" : "Add to Playbook Library"}
            label={copy.to ? "Name in this workspace" : "Name in the Playbook Library"}
            button="Add"
            field="/as"
            start={startName(copy)}
            failed="Couldn't add it."
            onSubmit={(name) => copyTo(copy, name)}
            onClose={() => setCopying()}
          />
        )}
      </Show>
    </Page>
  );
}

function placeOf(playbook: api.Playbook, copy: api.Playbook | undefined): string | undefined {
  if (copy) return `In this workspace as ${copy.name}.`;
  if (playbook.copied_from) return `From ${playbook.copied_from} in the Playbook Library.`;
  return undefined;
}
