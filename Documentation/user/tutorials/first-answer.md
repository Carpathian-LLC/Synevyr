---
covers:
  - synevyr daemon
  - synevyr status
  - synevyr provider catalog
  - synevyr provider add
  - synevyr provider list
  - synevyr provider remove
  - synevyr models
  - synevyr ask
  - protocol.version
  - daemon.status
  - provider.catalog
  - provider.add
  - provider.list
  - provider.remove
  - model.list
  - session.complete
  - session.delta
  - $/cancel
---

# Your first answer through Synevyr

By the end of this tutorial you'll have the Synevyr daemon running on your machine, an AI provider connected to it, and an answer streamed back from a model through it. A provider is any AI platform the daemon can send work to: a hosted one such as OpenAI, Anthropic, Google Gemini or Carpathian AI, or a model running on your own machine through Ollama or LM Studio.

You need:

- Rust, installed with [rustup](https://rustup.rs), to build the `synevyr` command.
- A checkout of the Synevyr repository.
- Either an API key for a hosted platform, or a local model server such as Ollama already running.

Each step also names the protocol method the command calls, for when you're writing your own client against the daemon.

## 1. Install the command

You'll use one command, `synevyr`, for everything: it runs the daemon and talks to it. From the repository folder, build and install it:

```console
$ cargo install --path crates/cli --locked
```

Cargo puts `synevyr` in `~/.cargo/bin`, which rustup already added to your `PATH`. Check it's there:

```console
$ synevyr --version
synevyr 0.1.0
```

## 2. Start the daemon

The daemon is the part of Synevyr that stays running. It holds your providers, keeps their keys in your operating system's keychain, and routes each request to a model. Start it in a terminal of its own:

```console
$ synevyr daemon
Synevyr daemon listening on /Users/you/Library/Application Support/ai.Carpathian.Synevyr/synevyr.sock
Press Ctrl-C to stop.
```

The path is the socket that clients connect to. Only your user account can open it. Leave this terminal running and open a second one for the rest of the steps.

On a Mac and on Linux, a socket's whole path has a limit: 103 bytes on a Mac and 107 on Linux. If the path to your account's folder is long enough to run past that, the daemon stops at once, says how long the path is, and the line under the error says `Choose one with --home.` Start it from a folder with a shorter path, such as `synevyr daemon --home ~/.synevyr`, and give the same `--home` on every command after it.

While it runs, the daemon writes its warnings and errors to `daemon.log` in its home folder, the folder that holds the socket on macOS and Linux. [Read the logs](desktop-app.md#read-the-logs) lists that folder on each system and says what each line means.

## 3. Check it's answering

```console
$ synevyr status
Daemon 0.1.0 on protocol 1.4, up 3s, 0 provider(s) connected.
```

Every command opens a connection and first agrees on a protocol version with `protocol.version`, then makes its call. This one calls `daemon.status`.

If you see `error: no Synevyr daemon is running at ...`, the daemon from step 2 isn't running, or it's using a different `--home`.

## 4. Pick a platform

See every platform the daemon knows how to reach:

```console
$ synevyr provider catalog
PLATFORM           NAME                          KEY       ADDRESS
openai             OpenAI                        required  https://api.openai.com/v1
anthropic          Anthropic                     required  https://api.anthropic.com
gemini             Google Gemini                 required  https://generativelanguage.googleapis.com
azure-openai       Azure OpenAI                  required  pass --url
mistral            Mistral                       required  https://api.mistral.ai/v1
groq               Groq                          required  https://api.groq.com/openai/v1
deepseek           DeepSeek                      required  https://api.deepseek.com/v1
xai                xAI                           required  https://api.x.ai/v1
openrouter         OpenRouter                    required  https://openrouter.ai/api/v1
together           Together AI                   required  https://api.together.xyz/v1
fireworks          Fireworks AI                  required  https://api.fireworks.ai/inference/v1
cohere             Cohere                        required  https://api.cohere.ai/compatibility/v1
carpathian         Carpathian AI                 required  https://api.carpathian.ai/ai/v1
ollama             Ollama                        optional  http://127.0.0.1:11434/v1
lm-studio          LM Studio                     optional  http://127.0.0.1:1234/v1
llama-cpp          llama.cpp server              optional  http://127.0.0.1:8080/v1
vllm               vLLM                          optional  http://127.0.0.1:8000/v1
openai-compatible  Any OpenAI-compatible server  optional  pass --url
```

This calls `provider.catalog`. The platforms marked `optional` run on your machine and don't need a key. For a server the list doesn't name, use `openai-compatible` with `--url`.

## 5. Connect a provider

Connecting checks that the platform answers, finds the models it offers, and stores the key in your keychain. The key never goes on the command line, where other programs on your machine could read it.

For a hosted platform, the command asks for the key without showing what you type:

```console
$ synevyr provider add anthropic
API key for Anthropic:
```

Once the key checks out, it prints `Connected anthropic with` the number of models it found, then one model per line.

To pass the key from a script instead, pipe it in on standard input:

```console
$ printf '%s\n' "$ANTHROPIC_API_KEY" | synevyr provider add anthropic --key-stdin
```

For a local server, there's no key to give:

```console
$ synevyr provider add ollama
Connected ollama with 2 model(s):
  llama3.2
  qwen3
```

The models listed are whatever your account or your server offers. This step calls `provider.add`. If the key is wrong or the server isn't running, it stops with the platform's reason and connects nothing.

When the problem is something you gave, the line under the error names the flag that fixes it. Each provider needs its own name, so adding the same platform twice stops like this:

```console
$ synevyr provider add ollama
error: A provider called ollama is already connected. Give this one another name.
Choose the name with --name.
```

A platform with no fixed address points you to `--url` the same way, a missing key to `--key-stdin`, and a platform name Synevyr doesn't know to `synevyr provider catalog`.

Want two accounts on the same platform? Give the second one a name: `synevyr provider add openai --name openai-work`.

## 6. See every model

```console
$ synevyr models
ollama/llama3.2
ollama/qwen3
```

Each model is named `provider/model`. This calls `model.list`, which asks every connected provider afresh, so a model you've just pulled into Ollama shows up here. A provider that doesn't answer is listed with its reason instead of hiding the rest.

## 7. Make a workspace

Every chat happens in a workspace, a folder for one of your projects where the model can keep files. Make one before you ask:

```console
$ synevyr workspace create Router
Made workspace 1, Router, in /Users/you/Library/Application Support/ai.Carpathian.Synevyr/workspaces/1.
```

The number is the workspace's id, which `ask` takes next. [Workspaces](workspaces.md) shows what goes in one.

## 8. Ask

```console
$ synevyr ask --workspace 1 --model ollama/llama3.2 "What does a router do, in one sentence?"
A router forwards data between networks, choosing the path each packet takes.
(ollama/llama3.2)
```

The answer prints as the model writes it, and the last line names the model that answered. This calls `session.complete`, and each piece of the answer arrives as a `session.delta` notification while it runs. A model that ends its lines the Windows way, with a carriage return before each line break, prints as plain lines. A carriage return on its own, which could send the cursor back over a line you've read, prints as `\u{d}`, and [Tools models call](tools.md) shows how `ask` prints other characters that could hide text.

When only one model is connected, you can leave out `--model`. You can also name a model without its provider, such as `--model llama3.2`, when only one provider offers it. If two providers offer it, Synevyr won't guess: it stops and lists both, so you can pick one with its `provider/` prefix.

When `ask` can't pick a model, the line under the error names the command that helps, the same way step 5 names a flag. Asking before any provider is connected stops like this:

```console
$ synevyr ask --workspace 1 "What does a router do?"
error: No AI provider is connected. Connect one, then try again.
Run `synevyr provider catalog` to see the platforms, then `synevyr provider add <platform>`.
```

A model no connected provider offers points you to `synevyr models`, and several models with none named point you to `--model`.

## 9. Stop an answer partway

Ask for something long, then press Ctrl-C while it's printing:

```console
$ synevyr ask --workspace 1 "Write a long story about a lighthouse."
The keeper climbed the stairs^C
error: Cancelled before it finished.
```

The command sends `$/cancel`, and the daemon closes its request to the provider, so the model stops writing an answer you've stopped reading.

## 10. Disconnect a provider

```console
$ synevyr provider list
NAME    PLATFORM  MODELS  ADDRESS
ollama  ollama    2       http://127.0.0.1:11434/v1
$ synevyr provider remove ollama
Disconnected ollama and deleted its key.
```

`provider list` calls `provider.list`, and `provider remove` calls `provider.remove`, which deletes the key from your keychain too.

To stop the daemon, press Ctrl-C in its terminal. It prints `Stopped.` and removes its socket. Your providers and keys stay saved for the next time you start it.

## What to try next

- Connect a second platform and ask the same question of a model on each with `--model`.
- Run everything against a scratch setup with `--home <folder>` on every command, which keeps it apart from your saved providers. Give it a new or empty folder: Synevyr makes the folder private to you, so it won't take over one that already holds other files.

## Keywords

tutorial, first answer, getting started, install, synevyr daemon, daemon log, daemon.log, synevyr status, provider catalog, provider add, provider list, provider remove, models, workspace, synevyr workspace create, ask --workspace, ask, API key, keychain, error, which flag to use, which command to run, no provider connected, --home, socket path too long, --name, --url, --key-stdin, name already connected, OpenAI, Anthropic, Gemini, Azure OpenAI, Carpathian AI, Ollama, LM Studio, local models, streaming, Windows line endings, carriage return, cancel, protocol.version, daemon.status, provider.catalog, provider.add, provider.list, provider.remove, model.list, session.complete, session.delta, $/cancel
