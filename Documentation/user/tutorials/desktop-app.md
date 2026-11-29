---
covers:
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

# The Synevyr app

The Synevyr app puts everything in one window: connect your AI platforms, see their models, and ask any of them a question. No terminal needed once it's open.

You need:

- Rust, installed with [rustup](https://rustup.rs).
- Node.js, which builds the screens the window shows.
- A checkout of the Synevyr repository.
- An API key for a hosted platform, or a local model server such as Ollama already running.

## 1. Build the screens

The window's screens are built once, before the app. From the repository folder:

```sh
cargo xtask console
```

The first run installs the packages the screens need, so it takes a minute. You'll see `built in` when it's finished.

## 2. Open the app

```sh
cargo run -p synevyr-app
```

The first build takes a few minutes. After that, the Synevyr window opens on **Home**: what needs you, what's running, and your workflows.

The sidebar is split in two. **Work** holds Home, Approvals, Workflows and Runs, where you'll spend your time. **Platform** holds Agents, Connections and Settings, which you set up once.

If Synevyr is already running on this machine (say, from `synevyr daemon` in a terminal), the app uses it. If not, the app starts its own and stops it when you close the window. If the one it's using stops while the app is open, your next click starts a fresh one inside the app, so you don't have to restart anything. **Settings** tells you which.

## 3. Connect a provider

Open **Connections**. On the **Providers** tab, pick a platform, paste its API key, and select **Connect**. For a local server such as Ollama, leave the key blank.

Nothing is saved until the platform answers. When it does, you'll see the provider listed with its model count. Keys go to your system keychain, never to a file. Connecting calls `provider.add`; the list comes from `provider.list`, and the platform choices from `provider.catalog`.

Connecting a second account on the same platform? Give it a name, such as `openai-work`.

## 4. See your models

The **Models** tab lists every model your providers offer, grouped by provider. Select **Refresh** to ask them again. A provider that could not be reached shows why, and the rest still list. This tab calls `model.list`.

## 5. Try a model

The **Try a Model** tab is for a quick question before you build a workflow around a model. Pick a model, type your question, and press Enter. The answer streams in as the model writes it, through `session.complete` and its `session.delta` updates. Shift and Enter adds a new line.

Select **Stop** to end an answer early. That sends `$/cancel`, and the provider call stops too. Leaving the tab mid-answer stops it the same way, so nothing keeps writing where you can't see it. **New conversation** clears it.

## 6. Disconnect a provider

On the **Providers** tab, select **Disconnect** on the provider's card, then **Disconnect and delete key**. This removes the key from your keychain and calls `provider.remove`. Changed your mind? Select **Cancel**.

## What's next

[Workflows](workflows.md) shows how to chain models and approvals and run them. The same daemon also answers the `synevyr` command and any agent you point at it; [Your first answer through Synevyr](first-answer.md) walks through the command side. **Settings** shows what's running, which calls `daemon.status`.

## Keywords

Synevyr app, desktop app, window, Tauri, console, home, approvals, workflows, runs, agents, connections, settings, connect a provider, API key, keychain, models, try a model, stream, stop, cancel, disconnect, cargo xtask console, cargo run synevyr-app
