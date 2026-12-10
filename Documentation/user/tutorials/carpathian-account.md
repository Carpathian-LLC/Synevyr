---
covers:
  - account.status
  - account.sign_in
  - account.progress
  - account.sign_out
  - access.list
  - access.apply
---

# Your Carpathian account

Some playbooks are locked until Carpathian grants you a level. A level is a step on Carpathian's ladder, such as Red Team, that opens the playbooks in its categories. Red Team opens Security Testing playbooks, for example, so a model can help you test a network you're authorized to test. You sign in to your Carpathian account from the app, apply for the level you need, and Carpathian decides. Synevyr then opens the playbooks your level covers and keeps the rest locked.

By the end of this tutorial you'll have signed in, read where you stand on each level, sent an application, and seen how a locked playbook tells you what it needs.

You need:

- The Synevyr app, open. [The Synevyr app](desktop-app.md) walks through installing it.
- A Carpathian account, and a web browser set as your computer's default.

## The levels

Carpathian's ladder has three levels today, and each one includes every level below it:

- **Basic** is open to everyone and needs no application. It opens Research, Writing and Data.
- **Defense Team** opens Defense.
- **Red Team** opens Security Testing.

Carpathian sets the levels and their categories, so the **Access** page always shows the ladder Carpathian sends, even after it changes.

## In the app

### 1. Sign in

Your Carpathian account lives in one place in the app: the **Carpathian Account** card in **Settings**. Open **Settings**, at the bottom of the sidebar, and select **Sign In** on that card. Your browser opens Carpathian's sign-in page, so you type your password into Carpathian's page, never into Synevyr. The card reads "Finish signing in in your browser. Synevyr waits here until you do." Sign in there. Carpathian's page may ask for a second step, such as a code from an authenticator app, before you allow Synevyr in; finish it in the browser as you would on Carpathian's site.

Back in the app, the card shows your name, your email and your level: the highest level Carpathian approved, or Basic until it approves one. If you change your mind before you finish, select **Cancel** on the card, and Synevyr stops waiting. If you don't finish within five minutes, the sign-in ends and the card says it wasn't finished in time; select **Sign In** to start again.

Synevyr keeps your sign-in in your computer's keychain, the same place it keeps your providers' keys, so you stay signed in after you quit. The window never sees your sign-in: only the Synevyr service holds it, and it's never written to a log.

### 2. See where you stand

Select **Access** in the sidebar, under **Platform**. Each level is a card with the categories it opens, under **Opens**, and its status:

- **Open to Everyone**: Basic, which you always hold.
- **Not Requested**: you haven't applied.
- **Pending**: Carpathian is reviewing your application.
- **Approved**: Carpathian granted it, and its playbooks are open to you.
- **Included**: you hold a higher level, which includes this one.
- **Denied**: Carpathian turned your last application down. The card gives Carpathian's reason, and you can apply again.

Carpathian may approve a level until a set date. Once that date passes, the level shows **Denied** with "Your access ended on" and the date, its playbooks lock again, and **Apply** lets you renew it.

If you're signed out, the top of the page says so, and **Open Settings** takes you to the **Carpathian Account** card to sign in.

Synevyr checks with Carpathian when you open the page, at most every ten minutes. If Carpathian can't be reached, the page shows the last answer it had under the note "Synevyr couldn't reach Carpathian's servers. Check your connection and try again." Playbooks that need a level stay locked until Carpathian answers.

### 3. Apply for a level

Select **Apply** on the **Defense Team** or **Red Team** card. The level's own page opens, with **Status** at the top and **Your Application** below it. If you aren't signed in yet, the page reads "You're signed out. Sign in under Settings to apply for a level." Select **Open Settings**, sign in, then come back to **Access**.

Fill in the form:

- **Organization** and **Role**: the company or group you work for, and your role there, such as Security engineer. Up to 200 characters each.
- **Intended use**: what you'll use the level's playbooks for. Up to 4000 characters.
- **Scope**: the systems and networks you'll point them at. Up to 4000 characters.
- Turn on **I'll use it only on systems I own or have permission to test**. Carpathian grants a level for authorized work only.
- Read Carpathian's **Acceptable Use Policy**, which the link in the card opens in your browser, then turn on **I accept Carpathian's Acceptable Use Policy**.

The **Shared With Carpathian** card below the form shows, field by field, exactly what Synevyr sends, and it changes as you type. That's everything: Synevyr sends no device details, logs, playbooks or prompts with it. Select **Send Application**. The level's status turns to **Pending**.

If a field is empty or too long, the field says so and nothing is sent. Open the level's page again later to see Carpathian's answer.

### 4. Find a locked playbook

Open **Playbooks** under **Library**. A playbook in a category your level doesn't cover shows a lock and "Locked. It needs the Red Team level from Carpathian." Select **Request Access** beside it to go straight to that level's page. The playbook editor shows the same lock at the top of the playbook's settings.

You can still read and edit a locked playbook. What the lock stops is a model taking it on. Pick it in **Chat** and the answer stops before it starts with "Security Testing playbooks need the Red Team level from Carpathian. Sign in under Settings, then apply for it under Access." A workflow step that takes it on fails with the same message. Once Carpathian approves you, the same chat or workflow works.

A playbook that needs a level stays locked when Synevyr can't confirm you hold it. If Synevyr's last check of your access is over ten minutes old and Carpathian can't be reached, the answer stops with "Synevyr's last check of your access is over 10 minutes old", followed by why Carpathian couldn't be reached. Playbooks in Basic's categories, or in a category no level names, never wait on Carpathian.

### 5. Sign out

Open **Settings** and select **Sign Out** on the **Carpathian Account** card. Synevyr tells Carpathian to end the sign-in, removes it from your keychain, and locks every playbook that needs a level again. Carpathian keeps your applications, so signing back in shows the same statuses.

## What the lock protects

The lock keeps people from using gated playbooks by mistake or without asking, and it means Carpathian has an application on file for anyone who uses them. It isn't a wall against someone who changes Synevyr's own code, since the playbooks in locked categories ship with the app today. Carpathian sending gated playbooks only to approved accounts is a later step.

## Keywords

Carpathian account, sign in, sign out, Carpathian Account card, Settings, Open Settings, your level, second step, authenticator code, two-factor, browser sign-in, Cancel sign-in, keychain, access ended, renew access, end date, access, Access page, access levels, levels, ladder, Basic, Defense Team, Red Team, Open to Everyone, Not Requested, Pending, Approved, Included, Denied, reason, apply, application, Organization, Role, Intended use, Scope, authorized work, Acceptable Use Policy, Shared With Carpathian, Status, Send Application, locked playbook, lock, Request Access, gated playbooks, Security Testing, Defense, could not reach Carpathian, last answer, ten minutes, account.status, account.sign_in, account.progress, account.sign_out, access.list, access.apply
