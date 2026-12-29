# Location beacons

The client can read where you are in the game and steer you back to a place you marked, like a car GPS. A marked place is a *beacon*.

## Before you start

1. In the game, open the console with `` ` `` and type `r_DisplayInfo 2`, or let the client add it to `user.cfg` (see *Game settings* below). The debug text in the corner must show the `CamDir` line, which says which way you face, and the `Zone` lines with your position.
2. In the client, switch screen reading on (`F10`). See [Screen reading](client-screen-reading).
3. Open the location window: tick `Location` under **Windows over the game** on Home, or give `Location window` a key in `Settings` › `Hotkeys`.

The window says what is missing when it cannot read a position, for example when r_DisplayInfo is off.

## Set a beacon

Press `Set beacon here` in the location window. It suggests a name from the place the game shows plus a number, such as `Area18 #2`: change it if you like, tick `Share with my org` to let your org mates use it, and press `Save beacon`. The `Set location beacon` key saves one at once with the suggested name. You can rename, share and delete your beacons later under `My beacons` in the window, or on the website's [Beacons](beacons) page.

## Steer to a beacon

Choose a beacon from the list: your own, and the ones your org mates share. The list follows the website within 15 seconds: when a mate renames or moves a beacon you steer to, the window follows; when they delete it or stop sharing it, the window lets it go and says so. The window shows a radar like the one in a ship's cockpit:

- the disc is the plane you fly in, and its top is where you look: your nose in a seat, where you face on foot;
- the beacon stands on a stalk above or below the disc, with how many metres up or down;
- past the radar's range it waits on the rim, with a chevron for above or below: turn until it is at the top;
- the range follows the distance on its own, down to 100 m as you get close (`auto` beside the range). Click the radar to fix it at 100 m, 300 m, 1 km, 2.5 km or 5 km instead, and click on round to `auto` again.

Under the radar are the distance, which way to turn (`Turn right 32°, pitch down 6°` or `Straight ahead`), and how close your present course passes the beacon and when (`On this course you pass 85 m from it in 3 s`). Steer until that number is small.

The window knows which way you face from the `CamDir` line. On a planet or moon it first learns how the planet turns, which takes about a minute there the first time; after that the client remembers it. Until then, sitting in a ship in the atmosphere with game telemetry (below) on, an arrow from your ship's compass shows the way. A beacon on a planet, moon or Lagrange point you are not near says so, by the name the star map uses (ArcCorp, Ita, ARC L2): fly there to get directions.

A beacon on a planet or moon turns with it, so a beacon at a landing zone stays at the landing zone while the planet spins. A beacon in space stays put in the star system.

## Org mates on the radar

Tick **Share my position with org mates in the same zone** in the beacon window. Mates in your main org who have ticked it too show on the radar while you are on the same shard and in the same zone (the same planet, moon, Lagrange point or patch of space): green while they are up, red and flashing while they are down, grey when dead. When a mate goes down the radar flashes red, and their name tops the list under it, with the distance. The radar shows mates even without a beacon.

Down needs the game's telemetry on (see below) for the mate who is down. Positions go through the website only while the box is ticked, every second while a mate is near and every five seconds otherwise, and are kept for twenty seconds: no history.

## Manage your beacons

Press `My beacons` at the bottom of the window to see the beacons you saved:

- **Rename:** click the name, type, and press `Enter` or `Save`. `Escape` keeps the old name.
- **Share:** tick `Shared` to let your org mates steer to it; untick to stop sharing.
- **Delete:** press `×`, then `Delete?` to confirm.

Your org mates' beacons are theirs to change. Exporting and importing beacons is on the website's [Beacons](beacons) page. Press `Done` to close the list.

## Game telemetry

Star Citizen can share some of what you see in the game with programs on your own computer. Turn it on in the game under `Options` › `Comms, FOIP, VR & Head Tracking` › `Game Telemetry`, or let the client add it to `user.cfg` (below). Also turn on `Game Telemetry Debug Info`: it adds the shard. With it on, the client gets:

- your ship's compass heading inside a planet's atmosphere, for directions before the window has learned how that planet turns,
- the game's own speed while you sit in a ship, more exact than the one worked out from the position, and whether you are in quantum travel,
- where you are by the game's own name (`ARC-L2 Lively Pathway Station`), the shard and the ship you fly, for your org mates and a new beacon's name,
- whether you are down, for your org mates,
- where a quantum jump took you, for your org's travel ranking: from 5.0 the game's log names the destination only by a number that changes from server to server. Telemetry gives the real place; without it the jump still counts, at the base points of an unknown system.

The position itself still comes from `r_DisplayInfo`: the telemetry has no coordinates. Without the telemetry, the place comes from the screen and the shard from the game's log, as before.

The game only shares it with programs that know its passphrase. The client reads the passphrase from the game's own settings, so there is nothing to do. If that fails, copy it with `Game Telemetry Passphrase` in the game's options and paste it under `Settings` › `Game install` › `Telemetry passphrase`, which also shows whether the client is connected. If you press `Regenerate` in the game, the client picks up the new one by itself; one you pasted must be pasted again.

## Game settings

The client asks once, on Home, whether to add two lines to the game's `user.cfg`. Tick the ones you want:

- **Position text:** `r_DisplayInfo = 2`, so the debug text is on from the start and you need not type it in the console. Level 2 adds the `CamDir` line the radar needs. A level of 3 or more you set yourself is kept.
- **Game telemetry:** `server.game.telemetry.enabled = 1` and `server.game.telemetry.debug.displayinfo = 1`, for the heading, speed, place and shard above. The game shares it with your own computer only. The 4.10 line `grpc.client.server.enabled` is taken out.

You can change your answers under `Settings` › `Game install` › `Game settings for the beacon window`. The client keeps the lines in `user.cfg`, also when StarConfig from United Danes writes that file. The game reads `user.cfg` as it starts, so restart the game after a change.

## Shards

Every game server group (*shard*) has its own copy of the universe. The coordinates of a place are the same on every shard, but what players left there is not: a ship, a crate or a crash site exists only on the shard it was on. A beacon set on another shard shows a warning, and you can still steer to it. A beacon in another star system gives no directions.

The window shows your shard and the beacon's by region and number, such as `EUW1B 050`; point at it for the full id the game joins with (`pub_euw1b_13459838_050`). `My beacons` shows it for each beacon. The id comes from the game's log or its telemetry. A beacon set with an older client has no id, and shows one only while you are on its shard.

The client tells the website which shard you are on, so the [Beacons](beacons) page can mark beacons on other shards.
