import { For, Show, createResource, createSignal } from "solid-js";

import * as api from "../api";
import { ago, nowSeconds } from "../text";
import { Card, Row, RowList } from "./Card";
import { Confirm } from "./Confirm";
import { Notice } from "./Notice";

export interface PastChatsProps {
  workspace: number;
  onOpen: (saved: api.SavedChat) => void;
  onDeleted: (id: string) => void;
}

const by = (chat: api.ChatSummary) =>
  chat.playbook === undefined ? chat.model : `${chat.model}, as ${chat.playbook}`;

export function PastChats(props: PastChatsProps) {
  const [listed, { refetch }] = createResource(() => props.workspace, api.chats);
  const [failed, setFailed] = createSignal<string>();
  const saved = () => api.loaded(listed) ?? [];

  const open = (id: string) => {
    setFailed(undefined);
    api
      .chat(id)
      .then(props.onOpen)
      .catch((error: unknown) =>
        setFailed(`Couldn't open the chat. ${api.failureOf(error).message}`),
      );
  };
  const remove = (id: string) => {
    setFailed(undefined);
    api
      .deleteChat(id)
      .then(() => props.onDeleted(id))
      .catch((error: unknown) =>
        setFailed(`Couldn't delete the chat. ${api.failureOf(error).message}`),
      )
      .finally(() => void refetch());
  };

  return (
    <>
      <Show when={failed()}>{(message) => <Notice kind="error">{message()}</Notice>}</Show>
      <Show when={listed.error}>
        {(error) => (
          <Notice kind="error">
            Couldn't load your past chats. {api.failureOf(error()).message}
          </Notice>
        )}
      </Show>
      <Card>
        <Show
          when={saved().length > 0}
          fallback={
            <Show when={api.loaded(listed)}>
              <div class="empty">No past chats yet. Send a message and the chat is kept here.</div>
            </Show>
          }
        >
          <RowList>
            <For each={saved()}>
              {(chat) => (
                <Row
                  title={chat.title}
                  detail={by(chat)}
                  onOpen={() => open(chat.id)}
                  trail={
                    <>
                      <span>{ago(chat.updated_at, nowSeconds())}</span>
                      <Confirm
                        label="Delete"
                        confirm="Delete Chat"
                        kind="quiet"
                        onConfirm={() => remove(chat.id)}
                      />
                    </>
                  }
                />
              )}
            </For>
          </RowList>
        </Show>
      </Card>
    </>
  );
}
