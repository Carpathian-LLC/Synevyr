---
covers:
  - account.status
  - account.sign_in
  - account.progress
  - account.sign_out
  - access.list
  - access.apply
  - content.status
  - content.refresh
---

# Your Carpathian account

Some playbooks come from Carpathian once it grants you a level. A level is a step on Carpathian's ladder, such as Red Team, that opens the playbooks in its categories. Red Team opens Security Testing playbooks, for example, so a model can help you test a network you're authorized to test. You sign in to your Carpathian account from the app, apply for the level you need, and Carpathian decides. Synevyr then downloads the playbooks and skills your level covers, and keeps the rest out of sight.

By the end of this tutorial you'll have signed in, read where you stand on each level, sent an application, and found the playbooks Carpathian sends you.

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

Your Carpathian account lives in one place in the app: the **Carpathian Account** card in **Settings**. Open **Settings**, at the bottom of the sidebar, and select **Sign In** on that card. No account yet? Select **Create Account** on the same card, and Carpathian's sign-up page opens in your browser. Your browser opens Carpathian's sign-in page, so you type your password into Carpathian's page, never into Synevyr. The card reads "Finish signing in in your browser. Synevyr waits here until you do." Sign in there. Carpathian's page may ask for a second step, such as a code from an authenticator app, before you allow Synevyr in; finish it in the browser as you would on Carpathian's site.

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

Carpathian may approve a level until a set date. Once that date passes, the level shows **Ended** with the date it ended, its playbooks and skills leave your lists, and **Apply** lets you renew it.

If you're signed out, the top of the page says so, and **Open Settings** takes you to the **Carpathian Account** card to sign in.

Synevyr checks with Carpathian in the background every ten minutes and when you open the page. If Carpathian can't be reached, your levels stay open for seven days from the last time it answered, through a restart too, and nothing leaves your lists. The page shows how long is left, such as "Synevyr can't reach Carpathian right now. Your levels stay open for 6 days while it keeps trying." Once the seven days run out, the page shows the last answer it had under the note "Synevyr couldn't get an answer from Carpathian, so this is the last list it got. Try again later.", and playbooks that need a level stay locked until Carpathian answers.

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

### 4. Get the playbooks for your level

Once Carpathian approves a level, Synevyr downloads its playbooks and skills. It does this when you sign in, when the app starts, and every hour after, so a new approval shows up within the hour. Each playbook comes with its Plays, the steps it runs in order, so it's ready to use as soon as it arrives.

The **Content** row on the **Carpathian Account** card in **Settings** says where the download stands, and it changes on its own as the download goes:

- "Downloading content." while Synevyr downloads. The sidebar shows "Downloading content" above "by Carpathian AI" at the same time, on every page, and the line goes away once the download ends.
- "Up to date with 1 playbook and 2 skills. Checked 5 minutes ago." once it's done, with how many playbooks and skills Carpathian sent you and when Synevyr last checked.
- "Couldn't download content." followed by the reason. When your connection is down, the reason is "Synevyr couldn't reach Carpathian's servers. Check your connection and try again." When your connection works and Carpathian's servers don't, it's "Carpathian isn't answering right now. Try again later." Synevyr keeps what it downloaded last time, so those playbooks stay in your lists.

To download right away, say just after Carpathian approves a level, select **Check Now** on the **Content** row. The row reads "Downloading content." at once. If a download is already running, **Check Now** lets it finish instead of starting a second one.

If Carpathian sends a playbook with a step this version of Synevyr can't run, Synevyr leaves that playbook out and keeps the rest.

Open **Playbooks** under **Library**. Each one Carpathian sent shows a **From Carpathian** pill where **Edit** would be. **Skills** shows the same pill on the skills it sent.

You can use these in **Chat** and in Plays like any other playbook, but you can't change or delete them, because Carpathian keeps them up to date for you. If you want your own version, make a new playbook and copy what you need into it.

A playbook or skill for a level you don't hold never shows up in your lists, and naming it gets the same answer as a name that doesn't exist. One name tells you more: a new playbook under the name of your own playbook, hidden because its level ended, stops with "A playbook called Firewall review is already saved, hidden until you hold its access level again. Choose another name." Saving your own playbook in a category your level doesn't cover, such as Security Testing without Red Team, stops at the **Category** field with "You don't have access to Security Testing. Apply for it on the Access page."

A level's playbooks stay closed when Synevyr can't confirm you hold it. If Carpathian last confirmed your access over seven days ago and can't be reached, the answer stops with "Synevyr couldn't reach Carpathian's servers. Check your connection and try again." If Carpathian's servers are down instead, it stops with "Carpathian isn't answering right now. Try again later." Playbooks in Basic's categories, or in a category no level names, never wait on Carpathian.

### 5. Sign out

Open **Settings** and select **Sign Out** on the **Carpathian Account** card. Synevyr tells Carpathian to end the sign-in, removes it from your keychain, and hides every playbook and skill that needs a level again. The **Content** row goes away with your account details until you sign back in. Carpathian keeps your applications, so signing back in shows the same statuses.

## What this protects

Carpathian sends a level's playbooks only to accounts it approved, so they never ship inside the app. That keeps people from using them by mistake or without asking, and it means Carpathian has an application on file for anyone who uses them.

## Keywords

Carpathian account, sign in, sign out, Carpathian Account card, Settings, Content row, Downloading content, Up to date, Couldn't download content, Check Now, download status, Plays, Open Settings, your level, second step, authenticator code, two-factor, browser sign-in, Cancel sign-in, keychain, access ended, Ended, renew access, end date, Create Account, sign up, From Carpathian, downloaded playbooks, read only, access, Access page, access levels, levels, ladder, Basic, Defense Team, Red Team, Open to Everyone, Not Requested, Pending, Approved, Included, Denied, reason, apply, application, Organization, Role, Intended use, Scope, authorized work, Acceptable Use Policy, Shared With Carpathian, Status, Send Application, gated playbooks, hidden playbooks, Security Testing, Defense, could not reach Carpathian, last answer, ten minutes, offline, seven days, countdown, stay open, account.status, account.sign_in, account.progress, account.sign_out, access.list, access.apply, content.status, content.refresh
