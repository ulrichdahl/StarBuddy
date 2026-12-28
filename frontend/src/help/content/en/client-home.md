# The client's Home page

Home is what the client opens on. It shows at a glance whether everything is running.

![The client's Home page](screens/client-home.jpg)

## The status boxes

- **Servers:** the Star Citizen services, from RSI's status page. Amber with a countdown when maintenance is announced.
- **Website:** whether the StarBuddy website the client is linked to answers, and who you are signed in as. `Open` opens it in the browser. Not linked, `Link` signs in on starbuddy.uniteddanes.org with the browser: approve the code it shows. Red with `Sign in` when the website no longer accepts this computer.
- **Game.log:** whether the log watcher is running, and how many events it has sent this session. `Start` and `Stop` it here.
- **Screen:** whether screen reading is on. Refinery reads and scanning need it. See [Screen reading](client-screen-reading).
- **Telemetry:** whether the game's telemetry is connected, and where the game says you are and on which shard. Red when the game refused the passphrase; grey when nothing needs it, with the beacon window closed, game status not shared and the Game.log watcher off. See [Game telemetry](client-beacons).
- **StarLabels:** whether the client is connected to UnitedDanes' StarLabels and StarConfig, and for which game version the files were installed. `Connect` opens the setup page on uniteddanes.org; press `Send to StarBuddy` there. Amber with `Install` when new settings are waiting. See [StarLabels](starlabels).
- **Game status:** whether you share your game status with your main org: whether you play, where, in which ship and on which shard. It is off until you press `Share`. Turned off, the website forgets it at once.
- **StarBuddy:** the client's version and when it last looked for a new one; it looks every half hour by itself. `Check` looks now, and a newer version shows the update banner at the top, also one you dismissed.

## Below the boxes

- **Tracker:** one of the windows over the game, shown here. Its label is a picker: `Refinery orders`, `Blueprint pools`, `Gathering` or `Your points`. The client remembers your choice, and starts on refinery orders. `Open window` shows that window over the game.
- **Recent from Game.log:** what the game logged this session: blueprints, missions, refinery jobs and travel, plus kills. A kill is a ship you destroyed, or your ship destroyed by someone else. Kills show in red with a skull. They stay on your PC and are never sent to the server.
- **Windows over the game:** every overlay window. Tick one to open it over the game, untick it to close it. See [Windows over the game](client-overlays).

## The menu

On the left: Home, Craft, Blueprints, Gathering, Refinery, My stash, Org, Tools and Settings. See [The client's pages](client-pages).

The `?` next to a page's name opens its help in your browser, in the client's language.
