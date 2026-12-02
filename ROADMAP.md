# Roadmap

What is left to do in SimQ. Items are ordered by how soon they are worth doing, not by size.

**Where things stand (2 December 2026):** version 0.8.0 is released (tag `v0.8.0` on `main`). 0.6.0 did most of sections 2–4 and 6, 0.7.0 added the web app (section 5), now live at <https://olsn-dev.github.io/simq/>, and 0.8.0 added logging in to a server (section 7). The team's server, **Uppsala Formula Student** (`Olsn-Dev/simq-server-ufs-door`), is live and listed in `servers.json`.

## 1. Check what has not been tested

These are built but have not been seen working in a real window or against the real services. Check them before relying on them.

- [x] **The new release workflow builds.** v0.7.0 and v0.8.0 were built on GitHub: the portable Windows program, the macOS disk image for Apple Silicon and Intel, the `.deb` and the AppImage. (v0.7.0 lacks the macOS files: GitHub had no free Mac. If that happens again: Actions → Re-run failed jobs.)
- [ ] **Install and start each release file** once: the Windows `.exe` and its icon, the disk image on an Intel Mac, the `.deb` and the AppImage.
- [ ] **The Renew… link** in the key warning, and the GitHub link next to it, in a real window. Covered by an automated test only.
- [ ] **The 0.6.0 features in a real window:** the Archive tab, the deadline line, More files (upload and download against GitHub), part History, the "New in this version" window, and the team key in the Keychain (macOS may ask once after an update).
- [ ] **AppImage update.** It should replace the AppImage file itself.
- [ ] **In-app update of the portable Windows program.** The update should replace the `.exe` where it lies and restart.
- [ ] **In-app update, the whole chain.** Download, replace and restart have been checked piece by piece, never from one released version to the next.
- [ ] **File upload, download and clean-up against the real GitHub repository.** Only tested against a fake server. Clean-up deletes files for everyone, so try it on something unimportant first.
- [ ] **Messages in the corner**, shown after saving a file or exporting the list.
- [ ] **Shortcuts** Ctrl/⌘+N, Ctrl/⌘+F and Ctrl/⌘+1–3. Only Esc has been tried in the app.
- [ ] **Calendar date picker** for the deadline.
- [ ] **Choosing regions on the car**: that one click adds or removes a region. Covered by automated tests only.
- [ ] **Colour menu, rename and notes** for departments and parts, and the save dialog for CSV export.

## 2. Small fixes

- [x] **The Dock icon on macOS goes back to the old one when the app is closed.** While the app runs it shows the new icon, which is built into the program. When it is closed the Dock shows the icon file inside the app bundle (`SimQ.app/Contents/Resources/SimQ.icns`), and that one is still the old one. Likely cause: the in-app update only replaces the program inside the bundle, not the icon file. To do: make the update replace the icon file too (or the whole bundle), and until then install the new version from the disk image once. If the old icon still shows after that, macOS has cached it: remove the app from the Dock and add it again.
- [x] **Names for the icon-only buttons** (light/dark, close, "more"), so that screen readers can announce them.
- [x] **Regions on the car from the keyboard.** The car only reacts to the pointer.
- [x] **Settings window on small screens.** It is centred and can reach above the top of the window when it is tall.
- [x] **Icon on the Download and Copy buttons**, like the other buttons.
- [ ] **Remove the rectangle zones from version 0.5.0** from the data model once no one runs that version. They are stored but never shown.
- [x] **Translate the README of the data repository** to English. Rewritten in the team's data repository with the web app, the server login and the admin's tasks.

## 3. Features

- [x] **"New in this version"**, shown once after an update.
- [x] **A warning before the team key expires.** Today the app only says "GitHub denied access" afterwards.
- [x] **English as the default language** (done as: a new installation follows the computer's language) for new installations, if the team is international.
- [x] **Several files per request**, for example a CAD file and a load case document.
- [x] **Archive old requests** (done as: automatic after 30 days, in an Archive tab), so that the "All" tab stays short without deleting anything.
- [x] **History of a part**: who changed its status and when. The data is already stored.
- [x] **Deadline reminders** inside the app for requests that are due soon.
- [ ] **A car drawing of the team's own.** Today every team has the same drawing and the same eleven regions.

## 4. Distribution

- [ ] **Sign the app.** Removes the warnings in Windows and macOS. Costs money: a code signing certificate for Windows and an Apple developer account for macOS.
- [x] **Linux package** (AppImage or .deb) instead of a tar file.
- [x] **macOS build for Intel Macs.** Only Apple Silicon is built today.

### Windows: only a portable program

The Inno Setup installer and the MSIX package for the Microsoft Store were both tried and dropped. Windows releases carry only the portable `simq-windows-x64.exe`, which updates itself from GitHub Releases. Settings live in `%APPDATA%` and `%LOCALAPPDATA%`, so they survive updates.

## 5. A web version

SimQ as a web page as well, on GitHub Pages, so it still needs no server of its own. It only works for teams that sync through GitHub: a web page cannot read a shared folder on the computer.

What carries over: the interface is egui, which also runs in the browser (WebAssembly), and the core (`model`, `hlc`, `ops`, `replay`) is plain Rust without files or network, so every app and the web page still get the same result. GitHub's API can be called straight from the browser.

What has to be built again:

- **The sync.** The app uses threads and blocking network calls (`ureq`), which the browser does not have. The GitHub sync must be rewritten for the browser's `fetch`.
- **The cache.** SQLite does not run in the browser. Replace it with the browser's own storage (IndexedDB), or read everything again on every visit.
- **Uploaded files.** Downloading the release assets may be stopped by GitHub's rules for web pages (CORS). Try it first; files may have to stay in the app only.
- **The team key** has to be kept in the browser, which is weaker than the Keychain. Say so on the page.

Steps:

- [x] **Read only.** The queue, an open request, the overview with the car and the statistics, read from the GitHub repository.
- [x] **Changes.** Take, mark as done, failed or cancelled, and comment. (Done as: the whole app, the same code as the desktop; tested against `tools/mock_github.py`.)
- [ ] **Files.** Tried in a browser against the real GitHub: uploads (uploads.github.com) and release downloads have no CORS headers, so the browser blocks them. The web app offers links only and points to the program for uploaded files. To change that, files would have to live somewhere a web page can reach, e.g. in the repository itself (`files/<sha>` through the contents API, at most 100 MB per file), with the program reading both places.
- [x] **Turn on GitHub Pages.** Live at <https://olsn-dev.github.io/simq/>; every push to `main` publishes it. All Pages sites of one account share the browser storage where the key is kept, so keep other Pages sites off `Olsn-Dev`.
- [x] **Test against a real repository.** Connecting with the real team key and creating the server worked.
- [ ] **A full day's use on the web.** Creating, taking and finishing requests from the web app against the real repository, and seeing them in the program.

## 6. Under the hood

- [x] **Keep the team key in the system's password store** (Keychain, Credential Manager) instead of in plain text in the settings file.
- [x] **Split `src/ui.rs`.** It has grown past 3,000 lines; the queue, the forms and the settings could be modules of their own, like the overview and the statistics.
- [x] **Fewer requests to GitHub when nothing happens.** Each app asks every 15 seconds. Longer pauses while the window is in the background would be kinder to the rate limit for large teams.

## 7. Logging in to a server

Released in 0.8.0. Members log in with e-mail and password instead of getting the team key; it still syncs through GitHub. See README, "Servers and logging in". The team's server, Uppsala Formula Student, is live.

- [x] Locked boxes (Argon2id, X25519, XChaCha20-Poly1305), formats and operations in `src/door`, with tests.
- [x] Log in, ask to join, create a server, let in, remove, change the key, in the program and the web app.
- [x] **Test with real GitHub.** One fine-grained token writes both repositories; the server was created, and the public door can be read without a key (checked: the server file and one admin box, no names or keys).
- [x] **The server in the list.** `servers.json` lists Uppsala Formula Student, so it shows in everyone's app.
- [x] **Renew the key from its warning:** Renew… opens the right setting, and a link opens the keys on GitHub.
- [ ] **The first member joins for real:** ask to join, the admin lets them in, they log in, in both the program and the web app.
- [ ] **Remove and change the key in the interface.** Tested in the door code and its tests, not by clicking.
- [ ] **"Remember me" on the web.** Today the opened key is kept in the browser like a pasted key. An option to only keep the locked box, and ask for the password each visit, would suit shared computers.
- [ ] **A member who changes their password.** Today: ask to join again.
- [ ] **Everyone's app after a key change.** Members get the new key the next time they log in; until then their sync fails with "denied". Could be detected and offered as "log in again".
- [ ] **The team key's expiry.** It was regenerated on 2 December 2026; note the new expiry date and renew in time (the app warns two weeks ahead).

## Not planned

- **Editing a request after it is created.** Requests are deliberately fixed; duplicate and delete instead.
- **Running simulations.** SimQ is the queue and the notice board, nothing more.
- **A server of its own.** The team syncs through a GitHub repository or a shared folder. The "servers" in section 7 are GitHub repositories with a login in front, not servers to run.
