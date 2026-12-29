# Changelog

Summarised changes between live releases. Dev builds show the commit list
since the last live release inside the client instead. The live release
workflow uses the matching section below as the GitHub release notes, and
the client shows it under "What's new".

## 1.4.2 — 2026-12-29

**Scan signatures read again when the badge moves, a tidier scan window, and beacons that say which shard they are on.**

### New

- **Beacons show their shard,** by region and number such as `EUW1B 050`, in the location window and on the Beacons page. The location window also shows the shard you are on. Beacons set from now on remember it.
- **Scan signature area in Settings.** Frame it again or clear it under Settings › Screen reading.

### Fixed

- **The scan no longer misses the number.** An area framed tightly around the badge lost it as soon as it moved. StarBuddy now also reads the space around the spot you framed.
- **A tidier scan window.** It shows the reading, or one line on what to do, and nothing else. The last reading stays when you switch the live scan off.
- **Security updates** for the website.

## 1.4.1 — 2026-12-28

**A beacon you just set stays set.**

### Fixed

- **A new beacon is no longer called deleted.** The location window could say a beacon you had just set "was deleted by its owner" and stop steering to it. The beacon was saved all along: you find it in the list under Mine.
- **Security updates** for the website and the client's libraries.

## 1.4.0 — 2026-12-28

**A helmet alarm for EVA, mission cooldowns, every pool mission with its rank and reputation, and kills you cannot miss.**

### New

- **HELMET! alarm.** Step out into EVA, or into air that cannot be breathed, with no helmet on, and the status window opens with a big blinking alarm. It goes away when the helmet is on.
- **Mission cooldowns.** When you finish a mission that has a personal cooldown, the pool window counts it down: yellow "might be ready" once the shortest cooldown has passed, green "Ready again" when it surely has. Ready missions stay listed for 15 minutes.
- **Every pool mission listed** in the blueprint pool window, with the rank it needs, where it is offered and the reputation it pays.
- **Kills show on Home and in the status window,** in red with a skull, so a kill never looks like an ordinary status.
- **The location window is a full feature,** no longer experimental.

### Fixed

- **Library updates** for the website and the client.

## 1.3.1 — 2026-12-27

**Screen reading waits for the game's window, and 5.0 recipes the wiki has not published yet.**

### New

- **5.0 recipes straight from the game files.** Blueprints the wiki has not listed yet still show their ingredients, quality requirements and stat changes.

### Fixed

- **No window picker while the game is starting (Linux).** Starting Star Citizen from the launcher no longer asks you to choose a window before the game's window is up. Screen reading waits a little after the game starts and then finds the window on its own.
- **Security updates** for the website and the client's libraries.

## 1.3.0 — 2026-12-22

**Ready for Star Citizen 5.0: the game's new telemetry, contracts and quantum jumps counted again, and a Home page that shows everything StarBuddy watches.**

### New

- **Game telemetry for 5.0.** StarBuddy reads the passphrase from your game profile, or you type it in Settings. Your place, server and ship come from the game itself, with the Game.log as the fallback.
- **Home shows every status in its own box:** the Game.log watcher, screen reading, telemetry, StarLabels/StarConfig, the StarBuddy website, location sharing and the client version. Each box has a button to connect, link, open or check for an update.
- **Quantum jumps name the real place.** 5.0 only logs a number that changes from server to server, so StarBuddy takes the place from telemetry. Without telemetry the jump still counts.
- **5.0 game data:** the new blueprint rewards and the quality bands of the new materials.
- **What's new reads as formatted text** in the update banner.

### Fixed

- **Completed contracts count again on 5.0.** The game stopped writing the line StarBuddy looked for.
- **StarLabels/StarConfig retries after 30 seconds** when the website could not be reached, instead of waiting three hours. A patch's language file is installed before the game starts.
- **Home's boxes no longer slide under the footer** in a small window, and a long status no longer hides the button.
- **Dev builds only offer newer dev builds,** never a numbered release.

## 1.2.1 — 2026-12-09

**Screen reading keeps its switch: once you've turned it on, it turns itself back on.**

### New

- **Screen reading remembers whether it was on or off,** the way location sharing does. Switched on for a refinery run? It is switched on again the next time StarBuddy starts and the game's window is there — waited for rather than given up on, since the game often starts after StarBuddy does. Restart just the game mid-session and the reading picks up again without a touch. Off stays off until you switch it on again.

## 1.2.0 — 2026-12-01

**Find your way back to a spot, and find your mates: a beacon window with a cockpit-style radar, and org mates shown where they are and when they are down.**

### New

- **Beacons (experimental).** Mark a spot in the game and steer back to it with a radar like a ship's: the disc is where you look, and the beacon stands above or below it. The range follows the distance down to 100 m, or you fix it. Share beacons with your org, and manage, export and import them on the website.
- **Org mates on the radar.** Tick a box in the beacon window and mates in the same zone show on your radar: green while up, red and flashing when they are down, with their distance listed under it.
- **Know when a mate is down.** With the game's telemetry on, the org list shows a red "Down: needs a medic" until a medic revives them or they respawn.
- **Places by their star map names.** The org list and the beacon window say ARC L2, Lorville or Everus Harbor, as the star map does.
- **The client checks for updates every half hour** while it runs, not only when it starts.

### Fixed

- **The org list keeps itself up to date.** You no longer have to reload it to see who came online, moved or went down.
- **Switching screen reading on from Home** opens Settings on the Screen reading tab.
- **The debug text reads with FSR upscaling,** and against snow, clouds and bright lamps.
- **A beacon a mate deleted is let go,** and one they rename or move is followed.
- **Dev builds update** without a signature error.

## 1.1.0 — 2026-11-23

**Getting started is easy: sign in with your browser, a short setup in the client, and a guide on the website. Solo play is welcome.**

### New

- **Sign in with your browser.** The desktop client opens the StarBuddy website, you approve the computer there, and you're done. There is no code to type. A pairing code still works as a fallback.
- **First-run setup in the client,** one card at a time: sign in, find Game.log, choose the game window and try a hotkey. Every step can be skipped, and you can run it again from Settings.
- **A Get started guide on the website** the first time you sign in: your handle, an org (optional) and the client (optional). It reopens from the avatar menu, and every page has its own help.
- **A Desktop client page on the website:** the right download for your system, sign-in with the browser, your paired devices, and StarLabels and StarConfig.
- **The scan window starts scanning when you open it.** If screen capture isn't set up yet, the window says so and shows you the one step to fix it.
- **The refinery reader finds the work order on screen by itself.** It offers that area for the next reads, and if your framed area stops matching, it finds the work order again. A long order that runs past the bottom of the screen asks you to scroll and read more rows. The rows from each read are added together.
- **Org join requests on Discord.** Org managers get a DM when someone asks to join, and the player gets one when accepted. The dashboard has a Review shortcut.
- **The sign-in page names your community's Discord server,** with its icon and a button to join it.
- **Download my data, and Delete my account,** in your Profile on the website.
- **Help buttons** on the client's StarLabels card and on the sign-in cards, and a new help topic for StarLabels and StarConfig.

### Changed

- **Empty pages explain what to do next,** on the website and in the client.
- **The intro video keeps its music low** under the narration and ends on a gentle fade.

### Fixed

- **A deleted account or a removed device no longer leaves the client half-paired.** The client says so on every page and asks you to sign in again. Anything it hadn't sent yet is delivered after you sign in.
- **A fresh install of the client really starts fresh.** It no longer brings back a pairing from the client's old name.
- **Members who don't accept Discord DMs** no longer fill the server's queue with retries.

## 1.0.6 — 2026-11-22

**Signing in lands you on the website, whatever your browser.**

### Fixed

- **No more "404 page not found" after signing in with Discord.** The way back from Discord pointed at a broken address, which only some browsers corrected by themselves. It is right for every browser now.

## 1.0.5 — 2026-11-22

**Signing in works for everyone, and a failed sign-in tells you to try again.**

### Fixed

- **Members of many Discord servers can sign in.** StarBuddy now asks your org's server directly whether you are a member, instead of reading a list that Discord cuts off at 200 servers.
- **A cancelled or interrupted sign-in returns to the login page** with "Sign-in failed. Try again." instead of an error page. That covers pressing Cancel at Discord, an old tab or the Back button, and blocked cookies.

## 1.0.4 — 2026-11-22

**Pick the reward pool you want, and filter blueprints by who owns them at a glance.**

### New

- **Choose which reward pool to track.** A blueprint that drops from several pools now lists them all, as "Faction · Pool" with how far through each you are, and you track the ones you want.
- **Four ownership filters as icons,** on Blueprints in the client and on the website: owned by me, owned in the org, not owned by me, and not owned by anyone in the org. Hover one for its name.

### Changed

- **The website's Blueprints checklist starts with every filter off,** like the client, so the blueprints you still need to tick are shown straight away.
- **The website's reward pools say who hands them out,** and its help explains that the desktop client is optional and what it adds.

## 1.0.3 — 2026-11-22

**Blueprints that follow the fabricator, a Home that shows your refinery orders, and help one click away.**

### New

- **Blueprints in the fabricator's order,** grouped and filtered like the website, one line per recipe. Keep the client open beside the fabricator and tick down the list with the arrow keys and Space.
- **Home shows one tracker of your choice:** refinery orders, blueprint pools, gathering or your points, exactly as its window shows it. Pick it from the card's title.
- **Refinery orders at a glance.** Each order fills up as it refines and turns green when it is ready, with its station, time left, ores and yield. The window's small size keeps just the station and time.
- **Help for every page.** A ? beside the page name opens its help on the website, in your language. The help also explains the website and how to get StarBuddy for your own Discord server.

### Changed

- **One icon for each thing, on the website and in the client:** a pin makes a blueprint a craft target, an eye tracks a reward pool.

### Fixed

- **Home no longer says no refinery order has been read** while one is waiting at the station. It now shows your orders from the website, not only the last one read this session.
- **On KDE, only StarBuddy's windows stay above the game.** Konsole, Firefox or anything else with "StarBuddy" in its title no longer does too.
- **Danish spelling and spacing:** the refinery window says Raffinaderi, its total yield is no longer run together with its label, and pieces are "stk.".

## 1.0.2 — 2026-11-22

**A compact Home, a hotkey for every window over the game, and the client tells you when a patched game is safe to start.**

### New

- **A hotkey for each window over the game,** and one key that hides and shows them all. None is set until you choose one under Settings › Hotkeys, where any key can now be removed, or all reset to the defaults.
- **"Safe to start" after a patch.** When the launcher finishes patching, StarBuddy brings the UnitedDanes language file up to date and says so in the status window and as a notification, so you know when to press Launch.
- **A new Home:** your four switches in one row along the top, each window's hotkey beside it, and a Game.log list that scrolls instead of growing the page.
- **Pin and unpin blueprints straight from the Blueprints and Craft lists,** and the tracker windows update as soon as you do.
- **Credits and licenses** in the client's settings and on the website's About page. You can also clear your own stock after a game wipe, under Profile › Your stock.

### Changed

- **Sharing your game status with your org is now opt-in.** Whether you play, where, in what ship and on which shard stays private until you switch it on, on Home or under Settings › General. This applies to everyone, including players who had it on before.
- **Scan training is for testers only,** set by a Discord role on the server. Testers sign in on the website once after this update to see it.

### Fixed

- **Scanning works on a new install again.** The screen-reading models now come with StarBuddy; the place they used to download from has closed, so "Scan now" failed on any computer that did not have them yet.
- **Windows over the game come back where you left them,** instead of every other time somewhere else.
- **Keys you set in KDE's own shortcut settings no longer switch off StarBuddy's other hotkeys,** and the training capture key no longer takes F9 from players who are not testers.
- **The Admin page shows only to officers of your main org,** and its clear acts on your main org. A player without an org gets a clear message instead of an error, and the sign-in page says why an account was refused.

## 1.0.1 — 2026-11-21

**A short video on the sign-in page shows what StarBuddy does.**

### New

- **An intro video on the sign-in page.** In under two minutes it shows the website and the desktop client, narrated in English or Danish to match the site's language.

## 1.0.0 — 2026-11-21

**StarBuddy 1.0: the whole site in a window over the game, and an org ranking built from what you actually play.**

### New

- **The client does what the website does, over the game.** A new main window, as a desktop window or an overlay on Insert, with Craft, Blueprints, Gathering, Refinery, My stash and Org. You no longer need a browser. Tracker windows for blueprint pools, gathering, refinery orders and your points sit over the game like the status window. The website has a new full-width look to match.
- **An org leaderboard from Game.log.** Contracts, finished refinery orders, new places each month and jurisdictions score points for your main org, and an org ranks by points per pilot who scored. The client follows the log on its own as soon as it finds the game.
- **See your org in the game.** The Org page shows who is playing, where, in what ship and on which build, with a globe when they are on your shard. You can switch it off under Settings › General.
- **Craft targets and reward pools.** Pin blueprints, and Gathering sums what to mine at the quality the recipes need and can post the list to Discord. Track reward pools to see what is still missing and which missions hand them out.
- **Ship names and game settings from UnitedDanes.** Set up StarLabels and StarConfig on uniteddanes.org, and StarBuddy installs global.ini and user.cfg into the game folder and keeps them current after each patch. Updates to StarBuddy itself now install in place, on Windows and from the AppImage.

### Fixed

- **Hotkeys are easier to sort out.** They are grouped as windows and screen capture, a problem with the desktop's hotkeys shows as a warning, the main window comes back where you left it, and the overlay has a quit button.
- **Blueprint names from the log resolve on Linux.** The game's language file was looked for in the wrong folder.
- **The refinery window reopens at start**, like the status and scan windows.
- **Every org mate's Discord avatar shows**, and a blueprint's detail tells where it drops and what it needs.

## 0.1.16 — 2026-10-21

**Move or sell a whole hold in one go, and keep the receipt.**

### New

- **Pick stacks and act on them together.** Your own stacks can be picked out of the materials and items lists, and the picking survives paging, so a hold gathered across three pages moves in one go. An org mate's stock stays visible to count, not to spend.
- **Move, sell or share what is picked.** Moving sets a new location. Selling takes a handle and a price: a handle StarBuddy knows gets the stacks, and one it does not gets only the record, because the stock left the books either way. Zero is a real price, and the way a gift is written down. Sharing hands whole stacks to the org, or takes them back.
- **Part of a stack.** Amounts are per stack and start at everything it holds; asking for less splits it, and the part that leaves becomes a row of its own.
- **A ledger of what changed hands**, readable from both ends — where that Iron went, and where this Iron came from — carrying what the stock was on the day.
- **Only your own**, a switch on both lists. Filters appear only on views they narrow, and the org matrices slant member handles so the numbers keep their width.

### Fixed

- **A craft spends your own stock before an org mate's.** At equal quality the list used to take whatever order the server sent; now yours comes first, then the member's name, so the list no longer shuffles between openings.
- **Blueprints say when no mission actually hands a pool out.** Contracts the game marks as not released are struck through, a pool nothing awards says so, and an earnable pool ranks above one that cannot be earned.
- **The server runs PHP 8.5.12**, pinned so a cached image can no longer hold the backend on an older patch.

## 0.1.15 — 2026-09-12

**Every blueprint now says which mission hands it out, and the site fits a screen stood on its end.**

### New

- **Where a blueprint comes from.** A recipe is not bought: finishing a mission draws one from a pool, and every blueprint now names the pool it sits in, how many of that pool's recipes you already hold, what else is in there — the ones you have marked, the rest a click away — and the missions that pay it out, listed by who offers them. Read out of the game's own data, which the wiki has nothing on.
- **The blueprint list carries it too**, as two sortable columns: the pool, and how far through it you are. Sort by progress to find the pool you are one mission from finishing.
- **The site fits 1080 pixels wide.** Below 1200 the menu folds to icons on its own, and the hamburger folds it either way at any width — a portrait second monitor spends its width on the tables instead of the chrome.
- **One place to add materials and items.** The entry box beside each table is gone; the button that opens the multi-row dialog sits at the end of the filter bar, and the filter bar shrinks to stay on one line rather than pushing it onto another.
- **System and location are one filter**, listed the way the craft type filter lists Armor and its subtypes: pick a system for everything in it, or a place inside it.

### Fixed

- **A misread material can be corrected after the fact.** A refinery order froze the moment its clock hit zero, so a name the reader got wrong — "Haestanite" for Hephaestanite — stayed wrong and the material never reached your inventory. An order is correctable at every stage now, and a correction to a collected one adds what was missing without touching what you are already holding.
- **An order is not collected while a material is unnamed.** Collecting is refused until every line the refinery is working on matches something, because after collection it is far harder to notice a haul came up short.
- **Saving a finished order no longer resets its clock** to zero and marks it in progress again.
- **One Levski, not two.** Locations are the shared catalogue now: a refinery order matches the station it read against it however it is spelled, and nothing a player does can add a place only they can see. Existing duplicates were folded into the catalogue's own entry, stock and orders with them.
- **The refinery list says where the haul is** — at the refinery while it refines, wherever you carried it once collected — instead of how it was refined.

## 0.1.14 — 2026-09-07

**Reading the screen is a switch you own, and the keys work while you fly.**

### New

- **Screen reading is off until you switch it on.** It reads one window — the game's — streamed by the desktop itself, so a panel can be read while the game is behind an overlay, covered, or not in front at all. Switching it on asks which window once and remembers the answer; a hotkey turns it on and off mid-flight, and everything that reads the screen is greyed out until it is on. While it runs, your desktop shows a window is being shared, because one is.
- **Hotkeys that work while the game has focus.** On Windows the keys are watched at the keyboard as well as registered with the system, because the system was accepting them and delivering none. On Wayland desktops they are registered with the desktop itself, which delivers them whoever is in front — the old X11 grab could only ever reach a program on the same X server, which a Wayland-native game is not. They are passed on untouched either way: the game still gets its F8.
- **F10 switches reading on and off**, and every hotkey row now says what it does and what it is set to.
- **System info**, in the overlay panel: one button, one block to copy into a bug report — the build, the machine, what the capture and the hotkeys are actually doing. It answers in one press what used to take an evening of questions.
- **Every game channel is found**, LIVE and HOTFIX automatically, PTU and TECH-PREVIEW offered but never chosen for you.

### Fixed

- **A refinery read takes seconds, not minutes**, and says how far it has got while it works. Pressing the key again during a read tells you where it is instead of refusing, and the window no longer sits there saying nothing at all.
- **Terminals that lay their panels out the other way round are read.** One station prints the state at a panel's right edge and the order number under it at the left, which read as no order at all: no materials, no method, no cost. The station's name is found even when the framed area cuts the title off.
- **A scan reports the signature it read.** The number was being read and thrown away whenever the icon beside it went unrecognised, and thrown away again whenever the reader gave the game's thousands comma back as a full stop — the same badge working one second and silent the next.
- **Signatures are read on every ship's HUD, not one.** The pin beside the number is drawn differently by each ship and the reader was told to expect the one shape it had been shown; across twenty-five screenshots from a MOLE, a Pisces and a Starrunner, twenty of the signatures on screen went unread for looking slightly wrong. What tells a badge from a bright speck is the number beside it, which is now what decides.
- **A scan reads the small area it is supposed to.** "Scan now" was searching the whole game window, thirty-six times more picture than the badge lives in, and weighing every lit thing in the HUD as a possible signature.
- Rows are no longer doubled when a long order is read twice to catch what scrolled, a row the server refuses is marked where it is wrong, rows can be added and removed by hand, and the processing time can be typed into.

## 0.1.13 — 2026-09-05

**The overlay windows behave.**

### Fixed

- **Clicks land in the game again.** Every overlay window was the size it was created at rather than the size of the panel it draws, and a window takes clicks over its whole rectangle whether or not it painted anything there — so a strip of screen below each window quietly swallowed clicks, and a window moved underneath another became unreachable. Windows are now the size of what they show, in every mode.
- A window's transparency is the slider's business alone. It used to change by itself when you clicked between an overlay and the game, which was the compositor fading an inactive window; the overlays now say they are not to be faded.
- **A refinery read is quick again, and says when it cannot be.** Each press used to load twelve megabytes of OCR models before looking at a single pixel; the models are loaded once and shared. Reading while a live scan is running gave a panel that sat on "reading the panel" for minutes, because both take every core they can get — it says which one to stop instead.
- The region selector can draw on a frame a live scan captured, not only one a refinery read did. On a game the screenshot tool can only reach as the active window, a live scan is often the only thing running with the game in front of it.

### For anyone working on the client

- `client/README.md` says how to build and run it locally, which takes about a minute and needs nothing from CI.
- `STARBUDDY_DEBUG_BOUNDS=1` outlines each overlay window and washes what it covers. A window is invisible where it does not paint, and that is the only way to see its real edge.

## 0.1.12 — 2026-09-04

**Refinery orders, and teaching StarBuddy to read the screen.**

### New

- **Refinery orders are tracked jobs.** A work order records the refinery, what it is refining, the method, the cost and when it will be done — and from the moment it is saved its yields exist as stacks sitting at the refinery marked **(refining)**, so a haul shows in the materials and craft lists while the job runs rather than appearing from nowhere at the end. The Refinery page lists orders with a live countdown; status follows whether the refinery still holds the materials, so a finished job nobody has picked up reads **Ready**. Collecting says where the materials actually went. Orders can be recorded and corrected by hand as well as captured, and deleted outright when one was recorded by mistake.
- **The client reads a refinement terminal off the screen.** Press the refinery key with a work order showing: the panel is captured, OCR'd and parsed into an order to check and save. The capture area is framed once by dragging over a still of the game. A long material list scrolls, so pressing again after scrolling adds the rows that were hidden. Quality is corrected against the eight bands the game gives each material, and material names against the catalogue.
- **Scan training.** A page where members contribute the screenshots that will teach StarBuddy to read in-game panels, and managers review them — mark the four corners, name the screen, sample the HUD colour off the panel itself. The capture key sends a screenshot straight from the game into your own queue. Approved captures download as a dataset, and `ml/` holds the training code for the panel detector that will replace the hand-drawn capture area.
- **Craft stats come from the recipe.** Each slot in a blueprint says which properties its material's quality moves and how far, so the crafted values are computed per property instead of averaging every material into one figure and applying it to everything. Fire rate and integrity are their own rows, temperature resistance splits into min and max, and each material lists the slot it fills and what it modifies.

### Fixed

- **Captures read the game's own window and nothing else.** The reader had two capture paths that returned different frames, and which one answered depended on what had focus — so on a game running in half the screen's width, a capture could take half the panel at half the size and come back empty. Pressing the hotkey in game failed while pressing it with the overlay focused worked, for a reason that had nothing to do with either.
- **The region selector shows what it is framing.** With no picture to draw on it used to open as a transparent sheet, which over a fullscreen game is painted black, so the area was drawn by guesswork. It keeps the frames the game gives up and draws on the last one, at its own size rather than stretched to the screen, with the area currently stored marked on it.
- **Quality, materials and the clock are read again.** A header the reader saw twice ended the table above its own first row; a row read as one line was dropped for having no separate cells; a time split into "0m" and "26s" was read as its first half, so a job under a minute showed no time left at all.
- Amounts convert on the way in — the terminal counts in cSCU — and material names are matched by what survives a language mod, so a renamed catalogue still finds its ore.
- Screenshot uploads no longer fail silently on size: PHP's stock limits sat under a single 1440p capture, and below them the file never reached the API at all.
- The refinery window is set in readable type and sized to what its table asks for, and a capture sends the OCR lines it worked from — which is what separates a frame that could not be read from one that was read and thrown away.

## 0.1.11 — 2026-09-01

**Bulk entry.**

- **Add multiple** now covers items too: the entry grid is one shared component, configured per page. Items get a free-solo catalog picker (an unknown name is kept as the class), whole-piece amounts, and a **quality** — typed rather than picked from bands, since bought and crafted gear carries a grade the catalog cannot know. Item stacks gain a nullable `quality` column, shown as a sortable list column and editable in the stack dialog; the single Add item form gains the field too, sticky between entries. Fresh item lines start on 500, the in-game spawn grade.
- The entry grid closes on a successful save and reports it in a snackbar; only lines the server refused keep it open, with their reason.
- Crafted items no longer carry their grade in their name. A craft used to write "Arclight Pistol (Q905)" because there was nowhere else to put it; it now fills the new `quality` column and the name stays what the blueprint calls it. Existing `(Qnnn)` suffixes are moved into the column by the migration, which puts them back if it is rolled back.
- Materials gains **Add multiple**: a spreadsheet-style entry grid, one line per stack, with the location set once for the whole batch and visibility per line (the blueprint list's marks — you alone, or the org — Space toggles, and a new line inherits the one above). Arrows move between cells, typing edits the focused one, Material is an autocomplete over the resource catalog and Quality a select of that material's known bands. Enter saves the line and moves to the next, Ctrl+Enter repeats a line with the amount cleared (the fast path for a haul of one material), Tab walks the cells, and the grid always ends on one empty line. Inside Amount, Ctrl+↑↓ still steps 0.01 and Shift+↑↓ 0.1 — the plain arrows now belong to the grid. Lines the server refuses stay put with the reason. The design study is `designs/material-entry-grid.html`.
- Materials, items and craft now label the column **Amount** rather than Quantity — "quantity" and "quality" are hard to tell apart at a glance, especially for dyslexic readers. Danish was already unambiguous (Mængde / Kvalitet).
- Fix: the item entry dropdown repeated its category headers — options arrived name-sorted while the list was grouped by category. Categories are now alphabetical (unknown last), best matches first within each.
- Fix: the dashboard's organization card and members dialog showed raw keys (`org.title`, `org.leave`, …) — the Org-view strings had replaced the old `org` block in both languages instead of joining it. All 22 strings are back.
- Fix: the materials list offered the edit pencil (and double-click) on org mates' org-visible stacks too; the server refused with 403 and the dialog only said "could not save". Only your own stacks are editable now — other rows show who owns them, as on the items page.
- Materials and items edit dialogs: a failed save or delete now shows the server's answer (status and message) after the generic text, so the cause is visible without opening the browser's network tab.
- Materials entry: after saving a stack the material stays selected (focus returns to it with the text pre-selected) and only quality + quantity clear — a run of the same material is Enter → quality → quantity → Enter; a different one is just typed over.
- Hosting fix: the database and dump storage are Docker named volumes (`pg-data`, `backups`); self-hosted installs keep host directories via the new `docker-compose.hostdata.yml`, which `update.sh` adds automatically when `${STARBUDDY_DATA_DIR}/postgres` exists. Coolify split the old `${STARBUDDY_DATA_DIR:-./data}/postgres:…` mount on the colon inside the variable default, leaving Postgres on an anonymous volume that was wiped on every deploy.
- Items and Materials pages get an **Org** view: everything members have made org-visible, one row per item (or material + quality) with the org total, how many stacks it sits in, and — blueprint-matrix style — a column per member showing how much they hold (hover: in how many stacks). Same search/system/location (and quality) filters as the stack list; sortable by name, quality, total, stacks, holders. New `/api/org/items` and `/api/org/materials`.
- Dev: `docker compose up` now runs the frontend through a Vite dev server with hot module reload — Caddy on `localhost:8080` proxies everything but the API to it, so cookies and Discord login work as in production. Production builds are untouched.
- Items page rebuilt around a real item catalog: `starbuddy:sync-item-catalog` mirrors every item the Star Citizen Wiki lists (~12k) nightly, and the entry form autocompletes on it — name or class, grouped by the wiki's type, pick → quantity → Enter with the same sticky location/visibility and Ctrl/Shift arrow steps as materials. Unknown names still save verbatim as the class. The list gains search, location and visibility filters, an edit dialog (quantity, location, visibility, delete; 0 removes) on your own stacks, and double-click to edit.
- Materials and items lists get a **System** column (sortable) and a system filter — several stations share a name across systems. One location picker everywhere (materials entry, materials/items filters and edit dialogs): grouped by system, landing zones first, every option a single ellipsised line with the full name on hover, and the picked value reads “System – Name”.
- Fix: sorting materials or items by location returned a server error (ambiguous `user_id` once `locations` was joined).
- Hosting: images report the release version (`composer.json` / bot `package.json`) when no `STARBUDDY_VERSION` build arg is given — Coolify deploys no longer show `dev`. `update.sh` still bakes in the exact git-describe string.
- Hosting: every long-running container has a Docker healthcheck (`web` = Laravel `/up` through Caddy, `bot` = new `GET /health` that reports the Discord session, `app` = FPM port, `queue`/`scheduler` = process, `reverb` = its `/up`, `redis` = ping), so Coolify and `docker compose ps` show real health. The SPA bundle is now baked into the `web` (Caddy) image — the one-shot `frontend` container and its volume are gone, so no container shows as *exited* after a deploy. The Caddyfile and Laravel's `public/` are baked into that image too instead of bind-mounted — Coolify relocates bind mounts and had turned the Caddyfile into an empty directory. Custom Caddyfile edits now need `up -d --build web`.
- Hosting: the reverse-proxy network name is `STARBUDDY_PROXY_NETWORK` (default `proxy`, `coolify` on Coolify) and HOSTING.md gains a Coolify deployment section.
- Hosting: `docker-compose.yml` alone is production (proxy network built in); `docker-compose.prod.yml` is gone, local development keeps its override. `update.sh` and the docs follow.

## 0.1.10 — 2026-08-28

**Blueprints handling.**

- Website: an About page — what StarBuddy is, where every piece of data comes from and how each service is used, how your own data is shared, the testers, and credits.
- Website blueprints page rebuilt around the in-game fabricator: a **Checklist** of every blueprint in the kiosk's category order (Ammo · Armor · Other · Vehicles · Weapons) with a live "Mine" tick, keyboard ticking, "Mark all shown as mine", and a **Matrix** with Type / Grade / Owners columns, your column clickable and a quick-add field (type, pick, Enter). Craft-list filters (search, category, grade, unowned switches), sortable columns, and a full pager (rows per page, direct page, numbered pages) on both. Grades show as A–D. One blueprint per player — no copies, no duplicate rows.
- Owners chips (craft list and blueprints) list the owning members in their tooltip.
- Blueprint info dialog (click a name on the blueprints page): lore, known stats with the span crafting quality can move them across, who holds it, mark/unmark as mine. Missions that award the blueprint will follow.
- Every list has the same footer — rows per page, direct page, numbered pages — and sortable columns (items and refinery orders gained server-side sorting).
## 0.1.9 — 2026-08-27

- Scan window redesigned as the Ledger: the mineral (or Debris / deposit) is the title with the cluster count in grey after it, a row with rarity, raw signature and resistance sits above a ledger with one row per composition band (mineral · share · resistance · quality), and the signature moves out of the headline. Debris pieces (2,000 each) are recognised.
- Scan window: a capture hiccup no longer leaves the window's red accent on after readings resume; the rarity shown is the raw-ore variant's, so it is never missing.

## 0.1.8 — 2026-08-27

- Scan v2: the signature is looked up in a reference table — the window names the mineral ("Lindinium", "Bexalite × 5" for a cluster), its share of the rock, companion minerals, resistance, instability, rarity and quality band; ground deposits are told apart from ship rocks. The table ships with the client and is refreshed from the server (`/api/scan/signatures`, `/api/scan/signature/{value}`); servers get `starbuddy:sync-scan-signatures` (run by update.sh).
- Rarity in the scan window is coloured like on the website (common … legendary).
- The badge detector finds the pin icon by shape in any HUD colour (the badge follows the ship's HUD theme — amber on a MOLE, cyan on an F7C-M), so other HUD marks are never read as a signature and the scan no longer reads its own window's title back as one.
- Live scan reads about once a second on the screenshot-tool route (was every 2–4 s).
- In-game scan window: F7 toggles a live reader that watches the signature area of the game frame and reads the amber signature badge with on-device OCR; "Scan now" reads one full frame. Models (≈15 MB) download once; nothing leaves your machine.
- Overlay windows docked top or bottom can be dragged left and right.
- Default hotkeys: F6 status window, F7 scan — both editable.
- "Find your installation…" folder picker when the LIVE folder is not detected; typed paths are remembered.
- Debug log (`starbuddy.log`, "Open log folder" in the footer) on every build; dev builds log at debug level.
- Linux: scan capture works with Wine's Wayland driver too — the desktop's screenshot tool grabs the active game window, so the signature area is measured on the game frame, not the whole desktop — and external tools run correctly from the AppImage.
- Dev builds are named by build stamp, check for newer dev builds, and list their changes since the last live release.
- Website: admin clear has a member picker and a patch-reset mode that lets you choose which material categories (and whether items) the wipe took.

## 0.1.7 — 2026-08-27

- In-game RSI status overlay: a frameless always-on-top window (hotkey) showing "All systems operational" or the maintenance/outage notice with a live shutdown countdown. Floating or docked placement, Full/Minimal size, per-window opacity, remembered position; KDE users get the window rule that keeps it above the game installed automatically.
- Client renamed to `starbuddy-client`; the installer removes the old StarMaker-era install and carries settings over.
- Credits (United Danes, DK-Raven, Claude.ai) in the footers; version and build shown in every client.
- Website: RSI maintenance alarm banner with local-time countdown and browser notifications; admin "game wipe" fix.

## 0.1.6 — 2026-08-26

- Maintenance alarm: the client shows the RSI service status and raises a native notification the moment a maintenance or outage notice appears.
- Times shown in your local timezone.

## 0.1.5 — 2026-08-26

- Craft list: sortable columns, "Have materials" bar split into private / org-suppliable / missing, size for vehicle components and weapons, new rarity colours.
- Update check with a clickable download banner.

## 0.1.4 — 2026-08-25

- Localisation (English, Danish) across web, bot and client.
- Bot commands under `/starbuddy`; refinery-completion pings.

## 0.1.1 – 0.1.3 — 2026-08-25

- Renamed to StarBuddy; fan-kit compliance (Made by the Community badge, notice); new logo and icons.
- Craft planner: pick stacks, quantity, blueprint uses; undo craft; product stats.
