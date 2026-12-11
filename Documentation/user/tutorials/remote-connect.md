---
covers:
  - connect.status
  - connect.turn_on
  - connect.turn_off
  - connect.pair_decide
  - connect.unpair
  - connect.models
---

# Remote connect

Remote connect lets you use this computer's Synevyr from carpathian.ai in a browser, so you can check a run, give your OK or start a playbook while you're away from your desk. It can also add Carpathian's models to your model list. It's off until you turn it on, and it lives on the **Apps** tab under **Integrations**.

Everything a browser sends goes through Carpathian sealed, so Carpathian passes it along without being able to read it. Your computer only answers a browser you paired with it, and you pair each one yourself by checking that both screens show the same 6-digit code. A pairing code is a short number worked out from both sides' keys and a random value each side picks, so a browser that someone else slipped in between would show a different number.

By the end of this tutorial you'll have turned remote connect on, paired a browser, added Carpathian's models, removed a browser and turned remote connect off.

You need a Carpathian account in an organization where you're allowed to connect Synevyr, with two-step sign-in on. Carpathian's sign-in page tells you when either is missing.

## In the app

### 1. Turn remote connect on

Open **Integrations**, select the **Apps** tab, and select **Turn On** on the **Remote Connect** card. Your browser opens Carpathian's sign-in page, where you pick the organization this computer joins. This sign-in is separate from the one under Settings, so turning remote connect off later leaves your account signed in. Synevyr keeps it in this computer's keychain.

The card then shows your organization and **Online** once the computer reaches Carpathian. If you close the browser instead, select **Cancel** on the card.

### 2. Pair a browser

On carpathian.ai, open Synevyr and choose this computer. A **Pair a Browser** card appears in the app with the browser's name and a 6-digit code. Check that the browser shows the same code, then select **Pair**. Select **Decline** when the codes differ or you didn't start the pairing. A pairing you don't answer within 5 minutes ends on its own.

The browser now shows under **Paired Browsers**. From it you can see your runs, start a playbook, give your OK to a step or a tool call, stop a run, see your models and workspaces, and chat in a workspace you pick. It can't change your playbooks, skills, tools, integrations, providers, memories or account, and it can't delete files. Each OK it gives covers only the step or call in front of it.

### 3. Add Carpathian's models

Turn on **Carpathian models** on the **Remote Connect** card. Carpathian's models join your model list next to your other providers, and what you use counts against your organization's Carpathian AI plan.

Chats with these models go to Carpathian's AI service, the way a chat with any provider goes to that provider, so they aren't end-to-end encrypted. The card says so beside the switch.

If the switch goes back off, the card says why:

- "Your organization has no Carpathian AI plan. Turn one on in Carpathian first."
- "You need permission to create AI keys in Carpathian. Ask an organization admin."

Turning the switch off takes the models out of your list and stops the key Synevyr was using.

### 4. Remove a browser

Select **Remove** beside a browser under **Paired Browsers**. Your computer stops answering it right away. To use that browser again, pair it again.

### 5. Turn remote connect off

Select **Turn Off** on the **Remote Connect** card, then **Turn Off and Unpair All**. Synevyr takes this computer out of your organization, stops the Carpathian models key, ends the sign-in and forgets every paired browser. Your account under Settings stays signed in.

## When the card says something else

- **Offline.** The computer can't reach Carpathian right now. Synevyr keeps trying on its own, and everything else in the app keeps working.
- **Removed in Carpathian.** Someone removed this computer from the organization in Carpathian, so remote connect turned off. Turn it on again to rejoin.

Remote connect runs inside Synevyr's background service, not the window, so a paired browser can still reach the computer with the window closed. It can't reach a computer that's asleep or shut down.

## What Carpathian sees

Carpathian sees which browsers and computers are paired, when each is online, and the size, kind and time of each message. It never sees a run, a chat, a tool call or a file, except for chats you have with Carpathian's own models.

To connect tools from MCP servers instead, see [Integrations](integrations.md).

## Keywords

remote connect, Apps tab, Integrations, Remote Connect card, Turn On, Turn Off, Turn Off and Unpair All, carpathian.ai, organization, Online, Offline, removed in Carpathian, pair a browser, Pair a Browser, pairing code, 6-digit code, Pair, Decline, Paired Browsers, Remove, end-to-end encrypted, sealed messages, Carpathian models, AI plan, AI key, permission to create AI keys, keychain, background service, connect.status, connect.turn_on, connect.turn_off, connect.pair_decide, connect.unpair, connect.models
