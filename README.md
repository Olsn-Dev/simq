<p align="center">
  <img src="assets/icon-256.png" width="112" alt="SimQ icon">
</p>

<h1 align="center">SimQ</h1>

<p align="center">
  <strong>The queue for your team's simulation requests.</strong><br>
  A small desktop app for Formula Student teams that keeps track of which simulations are needed,
  who is doing them, and where the input, report and results are.
</p>

<p align="center">
  <a href="https://github.com/Olsn-Dev/simq/releases/latest"><img src="https://img.shields.io/github/v/release/Olsn-Dev/simq?label=version" alt="Latest version"></a>
  <a href="https://olsn-dev.github.io/simq/"><img src="https://img.shields.io/badge/web%20app-open-c8102e" alt="Open the web app"></a>
  <a href="ROADMAP.md"><img src="https://img.shields.io/badge/roadmap-status-555" alt="Roadmap"></a>
  <a href="https://github.com/Olsn-Dev/simq/actions/workflows/release.yml"><img src="https://github.com/Olsn-Dev/simq/actions/workflows/release.yml/badge.svg" alt="Release"></a>
</p>

![SimQ with the queue on the left and a request open on the right](docs/screenshot.jpg)

- **The car at a glance.** An overview page shows a drawing of the car where every department marks its zones and tracks its parts.
- **Departments, filters and comments.** See who asks for what, filter the queue and discuss a request where it lives.
- **Files included.** Upload CAD files and reports through the app, or just link to where they are.
- **No server.** The team syncs through a private GitHub repository or a shared folder.
- **Works offline.** Changes are sent when the network is back.
- **No clashes.** If two people take the same request at the same time, everyone ends up with the same winner.
- **Swedish and English.** Each person chooses their own language. A new installation starts in the computer's language.
- **In the browser too.** A web version on GitHub Pages works against the same GitHub repository, with nothing to install.
- **Small and self-contained** for Windows, macOS and Linux: a single program on Windows, a disk image on macOS, a package or AppImage on Linux.

## Status

| ✅ Done | 🔄 In progress | 📋 Planned |
|---|---|---|
| Queue, overview and statistics | First members joining the server | Logging out, "Remember me", changing password |
| Program for Windows, macOS, Linux | A full day on the web app | Uploaded files in the web app |
| Web app | Every release file installed once | A car drawing of your own |
| Logging in to a server | Updating in the app, end to end | A signed app |

More in the **[roadmap](ROADMAP.md)**: what each version brought, what is being checked and what comes next.

**Contents:** [How it works](#how-it-works) · [The overview](#the-overview) · [Get started with GitHub](#get-started-with-github) · [Shared folder](#get-started-with-a-shared-folder-alternative) · [Download](#download-and-start) · [Servers](#servers-and-logging-in) · [Web app](#the-web-app) · [Roadmap](ROADMAP.md) · [Updating](#updating) · [Good to know](#good-to-know) · [For developers](#for-developers)

SimQ does not run any simulations. You do the actual work as usual in Ansys, SolidWorks, Fusion or whatever you use. SimQ is only the queue and the notice board.

There is no server of its own. The app on your computer syncs with everyone else's in one of two ways:

- **A server (recommended):** the team's GitHub repository behind a login. Members choose the server and log in with e-mail and password; the admin lets them in. See [Servers and logging in](#servers-and-logging-in).
- **GitHub with a team key:** a private GitHub repository and a shared team key. Team members only need the app and the key.
- **Shared folder:** an ordinary folder synced by, for example, Google Drive for desktop.

## How it works

1. Someone adds a need ("New request").
2. Someone else sees it in the queue and clicks "Take request".
3. When the simulation is done they click "Mark as done" and fill in where the report and the results are, plus a short summary.
4. Everyone on the team sees the same list and can open the report and results from there.

For every file (input, report, results) you choose how to point to it. You can upload the file through the app, or just save a link or a description of where it is:

| Kind | What you fill in |
| --- | --- |
| Google Drive | A link starting with `http://` or `https://` |
| Vault | A short description, e.g. `Uprights/v3/Assembly.iam` |
| Other | Free text, e.g. `The USB stick in the workshop drawer` |
| Upload file | Choose a file on your computer (at most 500 MB). Everyone on the team can then download it from the request |

### Departments, filters and comments

- **Department and part.** A new request can say which department asks for it and which part of the car it is about. Both are optional.
- **Filters.** Above the queue you can filter on department, simulation type, priority and person, show only your own requests or those due soon, and search. Click a column heading to sort by it; click again to reverse, and a third time to go back to the usual order. Filters and sorting are yours alone and are not synced.
- **Comments.** Open a request and write at the bottom of it. Questions and answers stay with the request.
- **New for you.** A blue dot marks your own requests (the ones you created or took) that someone else has changed or commented on since you last opened them. The "New for you" filter shows only those.
- **Deadlines.** A line above the queue points out active requests whose deadline has passed or is at most three days away. **Show them** (or the **Due soon** filter) lists only those.
- **Archive.** Requests that finished more than 30 days ago move to the **Archive** tab, so the other tabs stay short. Nothing is deleted, and a search in **All** still finds them.
- **More files.** Besides input, report and results, a request can have up to 20 more files: open it and click **Add file…** under **More files**. Team members on a version older than 0.6.0 do not see them until they update.
- **Duplicate.** A request cannot be edited, but **Duplicate…** opens a new one filled in from it.
- **Export CSV.** Saves the list as it is shown, for Excel or a meeting. The file uses semicolons between the columns.
- **Room for the request.** When a request is open beside the queue, the least important columns are hidden instead of cut off. They come back when you close it.
- **New in this version.** After an update, a window lists what changed, once.
- **Shortcuts.** Ctrl+N (⌘N on a Mac) starts a new request, Ctrl+F goes to the search field, Ctrl+1, 2 and 3 switch between Queue, Overview and Statistics, and Esc closes what is open.
- **It remembers.** The window size and position, the column widths, the page you were on, the tab and the filters are kept between starts.

## The overview

![The overview: the car from the side and from above, with the parts of the Aero department lit up](docs/overview.jpg)

The **Overview** page shows a drawing of a formula car, from the side and from above. It is there to make the state of the car easy to see.

1. **Add a department.** A department works like a folder. Type a name under "New department", or click **Add suggestions** to get Aero, Chassis, Suspension, Powertrain and Electronics, already placed on the car. Everything can be changed afterwards.
2. **Place it on the car.** Click the parts of the car that belong to the department: front wing, nose, front suspension, front wheels, monocoque and cockpit, sidepods, floor, engine cover, rear suspension, rear wheels and rear wing. Each part follows the shape of the car and is the same part in both views. A department can have several parts, and a part belongs to one department at a time. Click a part again to remove it, then **Save**. A new department goes straight to this step.
3. **Add its parts.** Each part in the list has a status: Not started, Design, Simulation, Manufacturing or Done. Change it as the work moves on. A part can also have a short note, and **History…** in its menu shows who changed it and when.

The parts of the car can also be chosen with the check boxes above the drawing, which work from the keyboard.

The colour of a department's shapes shows how far its parts have come, from red over amber to green. A red badge with a number shows how many simulation requests the department has open. Grey means the department has no parts yet. Point at a shape to light up everything that belongs to the same department, in both views. Click it to open the department. From there you can also create a simulation request for the department or for one part, and see its open requests. A click between the shapes does nothing.

Team members on a version older than 0.5.1 do not see departments that are placed on the car until they update. Zones drawn as rectangles in version 0.5.0 are no longer shown: place those departments again.

The **Statistics** page counts requests per status, department, simulation type and assignee, and shows the average wait and lead time.

## Get started with GitHub

### One person sets it up (once)

1. **Create a private repository** on GitHub, e.g. `simq-data`. Tick "Add a README file" so the repository is not completely empty. Use the repository only for this.
2. **Create an access token** that only applies to that repository: GitHub → Settings → Developer settings → Personal access tokens → Fine-grained tokens → Generate new token.
   - Repository access: **Only select repositories** and choose `simq-data`.
   - Permissions → Repository permissions → **Contents: Read and write**.
   - Choose an expiry date. When the token expires you have to create a new one and hand it out again.
3. **Put the team key together:** `owner/repo:token`, for example `myteam/simq-data:github_pat_…`.
4. **Share the team key with the team** in a private channel.

The team key is a password to the queue. Anyone who has it can read and change everything in the repository. Never put it in a public repository, on a web page or in a public chat. GitHub also revokes tokens it finds in public repositories. If the key gets out: delete it on GitHub and create a new one.

### Every team member

1. Download the app from **Releases** and start it (see below about the warning the first time).
2. Choose language, type your display name, choose **GitHub** and paste the team key.
3. Click **Start**.

You do not need a GitHub account of your own, or any other program.

Tip: if you put a text file called `simq-teamkey.txt` containing the team key in the same folder as the app, the key is filled in automatically at first start. Then all that is left is typing your name.

## Get started with a shared folder (alternative)

1. Install Google Drive for desktop from <https://www.google.com/drive/download/> and sign in.
2. One person creates a folder called **SimQ** in Google Drive and shares it with the team. Everyone needs **edit access**.
3. Everyone adds the folder to their own Drive: open it under "Shared with me", right-click and choose **Organise → Add shortcut**. If Drive runs in streaming mode: right-click the folder in Explorer/Finder and choose **Offline access → Available offline**.
4. Start the app, choose **Shared folder**, click "Choose folder…" and point to the **SimQ** folder.

## Download and start

Get the latest version for your system under **Releases** on the GitHub page:

- **Windows:** download `simq-windows-x64.exe` and put it where you like, for example in a folder of its own. It is the whole app: double-click it to start. Nothing is installed.
- **macOS:** open the `.dmg` file and drag `SimQ` to Applications. It runs on both Apple Silicon and Intel Macs.
- **Linux:** install the `.deb` package (Debian, Ubuntu), or download the `.AppImage` file, make it executable and run it.

The app is a single self-contained program. Nothing else needs to be installed.

The first time, you choose language (**Svenska** or **English**), display name and how the app should sync. Each person chooses their own language, and the team can mix freely. Everything can be changed later under **Settings**.

The app follows the computer's light or dark mode. The sun and moon button at the top right switches between them, and **Settings → Appearance** has all three choices.

### The app is not signed

We have no developer certificate, so both Windows and macOS warn the first time you start the app.

**Windows (SmartScreen):** When the "Windows protected your PC" box appears, click **More info** and then **Run anyway**.

**macOS (Gatekeeper):** Try to open the app once (you get a message that it cannot be opened). Then go to **System Settings → Privacy & Security**, scroll down and click **Open Anyway** next to SimQ. On older macOS it is enough to right-click the app and choose **Open**. You only need to do this once.

If it still does not work on macOS you can remove the quarantine flag in Terminal:

```bash
xattr -dr com.apple.quarantine /Applications/SimQ.app
```

## Servers and logging in

A server is the team's GitHub repository with a login in front of it. It still syncs through GitHub exactly as before; the difference is that members never handle the team key. Each one logs in with their own e-mail and password, and the admin decides who gets in.

**How it works.** Next to the private data repository the team has a small *public* "door" repository. It holds the server's name and one locked box per member. Each box contains the team key, locked so that only that member's password opens it (Argon2id and X25519, with XChaCha20-Poly1305). The admin locks a box without ever seeing the password. Names and e-mail addresses are locked with a key made from the team key, and the files are named by a hash, so the public repository shows no names, addresses or keys: only locked boxes. Logging in fetches your box, opens it with your password and then syncs with the key inside, in the program and in the web app alike.

**Create a server (admin).**
1. Connect the app with the team key as usual.
2. Create an empty, **public** repository on GitHub for the door, for example `team/simq-door`.
3. Give the team key write access to it as well (fine-grained token: add the repository, Contents: Read and write).
4. In the app: **Settings → Server**. Enter the server's name, the door repository, and your own name, e-mail and password. You become the admin.
5. To make the server easy to find, add it to [`servers.json`](servers.json) in this repository with a pull request: `{"name": "Team Racing", "door": "team/simq-door"}`. Members can also type the door repository by hand.

**Join (member).**
1. Start the app and choose **Server**, the server, and **Ask to join**.
2. Enter name, e-mail and a password (at least 12 characters; three or four words work well) and click **Make a request**.
3. Send the code that appears to the admin, for example in the team's chat. It holds no password.
4. When the admin has let you in, choose **Log in** with the same e-mail and password.

**Let in, remove, change the key (admin).** Under **Settings → Server**: paste a request code and click **Let in**; remove a member from the list. Someone who has been a member has had the team key, so after removing someone create a new key on GitHub (with access to both repositories), paste it under **Change the team key** and delete the old one on GitHub. The app puts the new key in every remaining member's box, and everyone's app picks it up the next time they log in.

**Good to know.**
- Use a long password. The boxes are public, so a weak password could be guessed offline; every guess is made slow on purpose, which is why logging in takes a moment.
- A forgotten password cannot be recovered: ask to join again and the admin lets you in again.
- Under the surface everyone still uses the same team key. The login decides who *gets* it, and someone technical who has logged in could copy it; that is why the key is changed when someone leaves.

## The web app

SimQ also runs in the browser, at the repository's GitHub Pages address (for this repository <https://olsn-dev.github.io/simq/>). It is the same app: the queue, the overview, the statistics, comments, departments and parts all work, and the team sees the same list whether they use the web app or the program.

- **Only with GitHub.** A web page cannot reach a folder on the computer, so the web app needs the team key. Teams that sync through a shared folder use the program.
- **Links, not uploads.** GitHub does not let web pages upload or download the files the program stores (they are release files without CORS headers, so the browser blocks them). In the web app, point to files with a Google Drive link, a Vault path or a description. Files uploaded from the program are listed, but are downloaded in the program.
- **The key is kept in the browser.** The team key, your name and a copy of the queue are saved in the browser, so the next visit starts at once and the queue can be read without network. On a computer others use, choose **Settings → Sign out of this browser** when you are done.
- **Mind the address.** Every GitHub Pages site of one account shares the same browser storage. Keep only SimQ on that account's Pages, or give the web app its own domain, so that no other page can read the key.
- **Always the latest version.** Reload the page to get it. "New in this version" is shown once, like in the program.

To publish it: under the repository's **Settings → Pages → Build and deployment**, set **Source** to **GitHub Actions**. The **Web app** workflow then builds and publishes it every time `main` changes.

## Updating

The app looks for a newer version every time it starts. When there is one, an **Update to …** button appears at the top right. Click it, wait for the download, and click **Restart**. You can also look manually under **Settings → Check for updates**.

The update is downloaded from this repository's Releases page. For that to work the repository must be public, or the team key must also be allowed to read it (Contents: Read-only). On macOS the app has to be in a folder you can write to, such as Applications, not opened straight from the disk image. The `.deb` package does not update itself: install the new package instead.

## Good to know

### It takes a moment before other people's changes show up

The app looks for news every 15 seconds, when the window gets focus and when you click **Sync now**. While the window is in the background it asks GitHub only every 90 seconds, which is kinder to GitHub's limits when the whole team keeps the app open. With GitHub, other people's changes normally show up within half a minute. With a shared folder, Drive also needs time, so expect a few seconds up to a minute. The status bar at the bottom shows when the app last synced.

### "Someone got there first"

Because there is a delay, two people can take the same request almost at the same time. Then the one who was first wins. Every app works out the same winner, regardless of the order in which the changes arrive.

The one who lost gets a box along the lines of: *"Anna took the request before you, so your change does not apply. The request is in progress (Anna)."* Your change stays in the request's history, marked as rejected, but it does not affect the request.

### Offline

You can keep working as usual. Changes are saved on your computer and sent when the network is back. With GitHub the status bar shows "No contact with GitHub, showing saved data" and how many changes are waiting to be sent.

With a shared folder: if the folder itself disappears (e.g. if Google Drive is not running) the status bar shows "Folder not found, showing saved data". Then you can read everything that has already synced, but not make changes until the folder is back.

### Never touch the files in `ops/`

The repository (or the shared folder) has a folder `ops/` with one small file per event (request created, request taken and so on). **Never edit, move or delete those files by hand.** The whole list is derived from them, and the app itself never changes or deletes a file that already exists. If you remove a file, requests can disappear or change status for everyone.

A request cannot be edited afterwards either. If something went wrong: duplicate the request, correct the copy and delete the original. Departments and parts are different: their names, zones and statuses can be changed at any time, and the latest change wins.

### Uploaded files

Choose **Upload file** as the kind for the input when you create a request, or for the report and results when you mark it as done. Whoever takes the request opens it and clicks **Download** to save the file to their computer.

- A file can be at most 500 MB. Zip large assemblies first.
- With GitHub the files are stored under **Releases** in the team's data repository (releases named `simq-files-…`), not in the repository itself. Never edit or delete those releases by hand.
- Uploading happens in the background and is queued if you are offline. Until an upload has finished, others who try to download are asked to try again in a moment.
- Everyone with the team key can download every file.
- Every download is checked against a checksum, so a damaged or altered file is never saved. The app never opens or runs the files.
- Team members on a version older than 0.4.0 do not see requests that use uploaded files until they update.

### Deleting a request

Open the request and click **Delete…**. The request disappears from the list for everyone on the team, and this cannot be undone. Anyone with the team key can delete. Nothing is removed from the repository: the deletion is just another event, and deleted requests are listed under **Settings → Diagnostics**.

Team members on a version older than 0.3.0 still see deleted requests until they update.

Uploaded files that belonged only to deleted requests can be removed under **Settings → Diagnostics → Clean up the files…**. That removes them for everyone and cannot be undone.

### Backup

- **GitHub:** the repository has full history. Every event is its own commit, so nothing disappears by mistake.
- **Shared folder:** Google Drive keeps version history and has a bin. Feel free to zip the whole folder now and then and keep it somewhere else.

### If something looks odd

Under **Settings → Diagnostics** you can see the number of events, the last sync, how many changes are waiting to be sent, files that could not be read and events that were rejected. The **Rebuild cache** button empties the app's local database and reads everything again. It is harmless: the database is only a copy.

Two weeks before the team key expires, the status bar says so, with **Renew…**, which opens the setting where the new key goes, and a link to your keys on GitHub. On a server only the admin renews the key. If you see "GitHub denied access", the team key has probably expired. Ask whoever set up the repository for a new one and paste it under Settings.

On macOS and Windows the team key is kept in the Keychain or the Credential Manager, not in the settings file. On macOS, after an update, the Keychain may ask once whether SimQ may read it: click **Always Allow**.

If you see "A new version of the app is available" or "Update the app", someone on the team has a newer version. Download the latest from Releases.

## For developers

The app is written in Rust with [egui](https://github.com/emilk/egui). SQLite is built into the binary.

```bash
cargo run --release
```

```bash
cargo test
```

Several instances on the same computer (for testing) are started with a configuration folder each:

```bash
cargo run --release -- --config-dir /tmp/simq-a
```

A new release is built automatically for Windows, macOS and Linux when a tag starting with `v` is pushed:

```bash
git tag v0.1.0 && git push origin v0.1.0
```

The web app is built with [trunk](https://trunkrs.dev) (`brew install trunk` or `cargo install trunk`):

```bash
trunk serve
```

To try it without a real repository, start the stand-in for GitHub's API in `tools/mock_github.py` and point a build at it. The address can only be set at build time, never from the page, so a link can never send the team key elsewhere:

```bash
python3 tools/mock_github.py
```

```bash
SIMQ_API_BASE=http://localhost:8787 trunk serve
```

Then open <http://localhost:8080> and use the team key `team/simq-data:mock_token_123`.

The car on the overview page is `assets/car.png`: white line art on a transparent background, tinted by the app for light and dark mode. The clickable parts are outlines traced over it in `src/ui/car.rs`, in the picture's own pixel coordinates.

The tag must match the version in `Cargo.toml`, or the release fails. Windows gets the bare program, macOS a disk image with one program for Apple Silicon and Intel, and Linux a `.deb` (from `[package.metadata.deb]` in `Cargo.toml`) and an AppImage.

The look is set in `src/theme.rs`: racing red on carbon grey, slanted primary buttons and the [Titillium Web](https://fonts.google.com/specimen/Titillium+Web) typeface (SIL Open Font License, see `assets/fonts/OFL.txt`). The button icons are drawn by `tools/make_icons.py`.

The app icon is drawn by a script. To change it, edit `tools/make_icon.py` and run it (requires Pillow):

```bash
python3 tools/make_icon.py
```

Keep the app's source code in a different repository from the team's data, and never put the team key in the source code.

### How the sync works

- Every change is a new file: `ops/YYYY-MM/<time>-<counter>_<client>_<id>.json`. No files are overwritten, so the content can never conflict.
- Departments, parts and comments are events in the same log. Setting a department or a part replaces its content, so the latest event in the order wins; deleting one is final.
- Every app replays all events in a fixed order (hybrid logical clock, then client ID and event ID) and builds its own local SQLite cache. The same files always give the same result.
- With GitHub the app works against a local copy of `ops/`, and a background thread keeps the copy and the repository equal through the GitHub REST API: new files in the repository are downloaded, new local files are uploaded as one commit each. The team key is stored in the Keychain (macOS) or the Credential Manager (Windows); on Linux, or if that fails, in plain text in the app's settings file.
- The web app runs the same code in the browser (`wasm32`). What the browser lacks is replaced: `fsx` keeps the folder in memory instead of on disk, `store_web.rs` keeps the cache in memory instead of SQLite, and `web/` talks to GitHub with `fetch` (events many at a time through GraphQL) and keeps the events in the browser's local storage between visits.
- Everything coming from outside is treated as untrusted input: files over 64 KiB, broken JSON, unknown fields and files with the wrong name or path are ignored. Only `http://` and `https://` links can be clicked.

The code is in `src/`: `model` (types), `hlc` (clock), `ops` (file format), `replay` (state machine), `store` (cache), `sync` (folder reading and background thread), `github` (sync with a repository), `blobs` (uploaded files), `export` (CSV and statistics), `config`, `i18n` (Swedish/English), `theme` (look and feel), `update` (in-app update), `news` ("new in this version"), `door` (servers and logging in), `fsx` (files on disk or in memory), `web` (the web app) and `ui` (with `ui/queue`, `ui/forms`, `ui/settings`, `ui/overview` and `ui/car` for the car, and `ui/stats`).

## Licence

SimQ is released under the [MIT licence](LICENSE). The Titillium Web typeface in `assets/fonts` has its own licence, the SIL Open Font License (`assets/fonts/OFL.txt`).
