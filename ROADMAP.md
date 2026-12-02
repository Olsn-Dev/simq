# Roadmap

Where SimQ stands, what is being checked right now, and what comes next.

**Latest version: [0.8.0](https://github.com/Olsn-Dev/simq/releases/latest)** · **Web app: [olsn-dev.github.io/simq](https://olsn-dev.github.io/simq/)** · *Updated 2 December 2026*

## At a glance

| Area | Status | |
|---|---|---|
| The queue, overview and statistics | ✅ Done | Archive, deadline reminders, several files per request, part history |
| Program for Windows, macOS and Linux | ✅ Done | Portable `.exe`, disk image for Apple Silicon and Intel, `.deb` and AppImage |
| Web app | ✅ Done | Same app in the browser; links instead of uploaded files |
| Logging in to a server | ✅ Done | E-mail and password, the admin lets members in; Uppsala Formula Student is live |
| Checking in real use | 🔄 In progress | First members joining, a full day on the web, every release file |
| Files in the web app | 📋 Planned | Needs files stored where a web page can reach them |
| Logging in, the next steps | 📋 Planned | Logging out, "Remember me", changing password, noticing a new key |
| A car drawing of your own | 📋 Planned | Today every team has the same drawing |
| Signed app | 📋 Planned | Removes the warnings at first start; costs money |

✅ Done · 🔄 In progress · 📋 Planned

---

## ✅ Done

### 0.8.0 — Logging in to a server

- **Servers.** Members log in with their own e-mail and password instead of getting the team key, and the admin lets them in. It still syncs through GitHub. The team key is kept in a locked box per member in a public "door" repository: no names, e-mail addresses or keys are visible there.
- **Create, let in, remove, change the key**, all under Settings → Server, in the program and the web app.
- **The server list** in [`servers.json`](servers.json). Uppsala Formula Student is the first server.
- **Renew the team key** straight from the warning that it is about to expire.
- Tested against the real GitHub: one key writes both repositories, and the door can be read without a key.

### 0.7.0 — The web app

- **SimQ in the browser** at [olsn-dev.github.io/simq](https://olsn-dev.github.io/simq/), published on every change. The same code as the program, so the queue looks the same everywhere.
- Works offline: a copy of the queue is kept in the browser.
- Settings → Sign out of this browser, for shared computers.

### 0.6.0 — A big round of features and fixes

- **Archive** tab for requests finished more than 30 days ago. Nothing is deleted.
- **Deadline reminders** above the queue and a *Due soon* filter.
- **Several files per request**, up to 20, besides input, report and results.
- **History of a part**: who changed it and when.
- **"New in this version"**, shown once after an update.
- **A warning two weeks before the team key expires.**
- **The team key in the Keychain** (macOS) or Credential Manager (Windows).
- **Fewer calls to GitHub** while the window is in the background.
- **Accessibility:** names for screen readers on icon buttons, the car's regions from the keyboard.
- **New installations start in the computer's language.**
- **Builds for every platform:** a portable Windows program, macOS for Apple Silicon and Intel, `.deb` and AppImage for Linux.
- Smaller fixes: the macOS Dock icon after an update, the settings window on small screens, icons on Download and Copy.

---

## 🔄 In progress

Built and released, now being checked in real use.

- [ ] **The first members join** Uppsala Formula Student: ask to join, get let in, log in — in the program and in the web app.
- [ ] **A full day on the web:** creating, taking and finishing requests from the web app, and seeing them in the program.
- [ ] **Every release file installed once:** the Windows `.exe`, the disk image on an Intel Mac, the `.deb` and the AppImage.
- [ ] **Updating in the app**, from one released version to the next, on each platform (the AppImage replaces itself, the Windows `.exe` too).
- [ ] **Uploaded files against the real GitHub:** upload, download and clean-up.
- [ ] **Removing a member and changing the key** by clicking through the app (so far tested in the code only).
- [ ] **Smaller things in a real window:** messages in the corner, keyboard shortcuts, the calendar for deadlines, choosing regions on the car, the colour menu and CSV export.

---

## 📋 Planned

### Logging in

- [ ] **Log out.** A clear *Log out* button for anyone logged in to a server, in the program as well as on the web: it forgets the key on that computer and goes back to the login screen, so someone else can log in. Today the web app can only sign out of everything in the browser, and the program has no way to log out at all.
- [ ] **"Remember me" on the web.** Choose whether the browser keeps you logged in, or asks for the password every visit (better on shared computers).
- [ ] **Change your password** without asking to join again.
- [ ] **Notice a new team key.** After the admin changes the key, offer "log in again" instead of a sync error.

### Web app

- [ ] **Uploaded files in the browser.** GitHub blocks file uploads and downloads from web pages, so files would have to be stored where a web page can reach them (for example in the repository itself, at most 100 MB per file), with the program reading both places.

### The app

- [ ] **A car drawing of your own.** Today every team has the same drawing and the same eleven regions.
- [ ] **Remove the old rectangle zones** from version 0.5.0 once no one runs it.

### Distribution

- [ ] **Sign the app**, so that Windows and macOS stop warning at the first start. Needs a code signing certificate for Windows and an Apple developer account.

---

## Not planned

- **Editing a request after it is created.** Requests are fixed on purpose: duplicate and delete instead.
- **Running simulations.** SimQ is the queue and the notice board, nothing more.
- **A server to run.** Teams sync through a GitHub repository or a shared folder. The "servers" above are GitHub repositories with a login in front, not machines to keep running.
