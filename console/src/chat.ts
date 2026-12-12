import { type Accessor, createSignal } from "solid-js";
import { createStore } from "solid-js/store";

import * as api from "./api";
import { createFormFailure } from "./failure";

export interface Exchange {
  id: string;
  message: string;
  reply: string;
  by: string;
  status: "writing" | "done" | "stopped" | "failed";
  failure: string;
  calls: api.ToolCall[];
  no_tools: boolean;
  echo?: string | undefined;
}

export interface ChatSession {
  model: Accessor<string>;
  choose: (model: string) => void;
  playbook: Accessor<string>;
  takeOn: (playbook: string) => void;
  renamePlaybook: (from: string, to: string) => void;
  refusedAt: (field: string) => string | undefined;
  draft: Accessor<string>;
  setDraft: (text: string) => void;
  exchanges: Exchange[];
  busy: Accessor<boolean>;
  send: (model: string, playbook: string, workspace: number) => Promise<void>;
  decided: (call: api.ToolCall) => void;
  stop: () => void;
  clear: () => void;
  conversation: Accessor<string>;
  open: (saved: api.SavedChat) => void;
}

function exchangesOf(saved: api.SavedChat): Exchange[] {
  return saved.messages.flatMap((message, at): Exchange[] => {
    if (message.role !== "user") return [];
    const next = saved.messages[at + 1];
    const reply = next?.role === "assistant" ? next : undefined;
    return [
      {
        id: crypto.randomUUID(),
        message: message.content,
        reply: reply?.content ?? "",
        by: saved.model,
        status: "done",
        failure: "",
        calls: [],
        no_tools: false,
        echo: reply?.echo,
      },
    ];
  });
}

function history(exchanges: Exchange[]): api.ChatMessage[] {
  return exchanges
    .filter((exchange) => exchange.status !== "failed" && exchange.reply !== "")
    .flatMap((exchange): api.ChatMessage[] => [
      { role: "user", content: exchange.message },
      {
        role: "assistant",
        content: exchange.reply,
        ...(exchange.echo === undefined ? {} : { echo: exchange.echo }),
      },
    ]);
}

function upsert(calls: api.ToolCall[], call: api.ToolCall): api.ToolCall[] {
  return calls.some((known) => known.id === call.id)
    ? calls.map((known) => (known.id === call.id ? call : known))
    : [...calls, call];
}

const UNFINISHED: api.CallStatus[] = ["pending", "waiting", "running"];

function stopUnfinished(calls: api.ToolCall[]): api.ToolCall[] {
  return calls.map((call) =>
    UNFINISHED.includes(call.status) ? { ...call, status: "stopped" as const } : call,
  );
}

const halted = (exchange: Exchange) =>
  exchange.status === "stopped" || exchange.status === "failed";

const FIELDS = ["/model", "/playbook"];

const refused = (why: api.Failure) => why.field !== undefined && FIELDS.includes(why.field);

export function createChat(): ChatSession {
  const [model, setModel] = createSignal("");
  const [playbook, setPlaybook] = createSignal("");
  const [draft, setDraft] = createSignal("");
  const [exchanges, setExchanges] = createStore<Exchange[]>([]);
  const [request, setRequest] = createSignal<string>();
  const [conversation, setConversation] = createSignal<string>(crypto.randomUUID());
  const refusal = createFormFailure(() => FIELDS);

  const choose = (next: string) => {
    setModel(next);
    refusal.clear();
  };
  const takeOn = (next: string) => {
    setPlaybook(next);
    refusal.clear();
  };
  const renamePlaybook = (from: string, to: string) => {
    if (playbook() === from) takeOn(to);
  };

  const send = async (to: string, as: string, workspace: number) => {
    const message = draft().trim();
    if (message === "" || to === "" || request() !== undefined) return;
    const messages = [...history(exchanges), { role: "user" as const, content: message }];
    const at = exchanges.length;
    const id = crypto.randomUUID();
    setExchanges(at, {
      id,
      message,
      reply: "",
      by: to,
      status: "writing",
      failure: "",
      calls: [],
      no_tools: false,
    });
    setDraft("");
    setRequest(id);
    let streaming = true;
    const onPiece = (piece: string) => {
      if (streaming) setExchanges(at, "reply", (sofar) => sofar + piece);
    };
    const onCall = (call: api.ToolCall) => {
      const where = exchanges.findIndex((exchange) => exchange.id === id);
      const exchange = exchanges[where];
      if (!exchange) return;
      const calls = upsert(exchange.calls, call);
      setExchanges(where, "calls", halted(exchange) ? stopUnfinished(calls) : calls);
    };
    try {
      const question = {
        model: to,
        playbook: as,
        workspace,
        conversation: conversation(),
        messages,
      };
      const answer = await api.ask(id, question, onPiece, onCall);
      refusal.clear();
      setExchanges(at, {
        reply: answer.text,
        by: `${answer.provider}/${answer.model}`,
        status: "done",
        no_tools: answer.no_tools,
        echo: answer.echo,
      });
    } catch (error) {
      const why = api.failureOf(error);
      if (why.code === api.CANCELLED) {
        setExchanges(at, "status", "stopped");
      } else {
        if (refused(why)) {
          refusal.fail(error);
          setExchanges((all) => all.slice(0, at));
        } else {
          setExchanges(at, { status: "failed", failure: why.message });
        }
        if (draft() === "") setDraft(message);
      }
      if (at < exchanges.length) setExchanges(at, "calls", stopUnfinished);
    } finally {
      streaming = false;
      setRequest();
    }
  };

  const decided = (call: api.ToolCall) => {
    const where = exchanges.findIndex((exchange) =>
      exchange.calls.some((known) => known.id === call.id && known.status === "waiting"),
    );
    if (where >= 0) setExchanges(where, "calls", (calls) => upsert(calls, call));
  };

  const stop = () => {
    const id = request();
    if (id) void api.cancel(id);
  };

  const clear = () => {
    if (request() !== undefined) return;
    setExchanges([]);
    setConversation(crypto.randomUUID());
  };

  const open = (saved: api.SavedChat) => {
    if (request() !== undefined) return;
    setExchanges(exchangesOf(saved));
    setConversation(saved.id);
    setModel(saved.model);
    setPlaybook(saved.playbook ?? "");
    refusal.clear();
  };

  return {
    model,
    choose,
    playbook,
    takeOn,
    renamePlaybook,
    refusedAt: refusal.errorAt,
    draft,
    setDraft,
    exchanges,
    busy: () => request() !== undefined,
    send,
    decided,
    stop,
    clear,
    conversation,
    open,
  };
}
