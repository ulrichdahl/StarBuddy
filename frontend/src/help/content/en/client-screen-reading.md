# Screen reading

The client can read two in-game panels for you: refinery orders and mining scan signatures. All reading happens on your own machine. Frames are read and dropped, and nothing leaves your computer unless you send it.

## Switch screen reading on

Press `F10`, or `Turn on` in the **Screen** box on Home. The first time, pick the game's window. The choice is remembered, so switching on again asks nothing.

On Windows a yellow border round the game shows that the window is being captured. Windows 11 lets StarBuddy switch it off. See [Troubleshooting](troubleshooting) if it stays.

## Read a refinery order

![The refinery order window](screens/client-refinery-order.png)

1. Open the work order at the refinery terminal in the game.
2. Press `F8`. The refinery order window shows what was read: station, method, every material with quality, amount and yield, the cost and the time.
3. If the list is longer than the panel, scroll it in the game and press `F8` again. The reads are merged.
4. Check anything marked for checking, and correct it in the window.
5. Press `Save order`. It is on your [Refinery](refinery) page on the website.

### The work order's area

![The refinery window offering the area it found](screens/client-refinery-area.png)

You don't have to frame the panel yourself. The first time you press `F8`, the client reads the whole screen and finds the work order by its text. An amber card at the top of the refinery window then asks **Use this area for the next reads?** Reads of just that area are faster and more reliable: press `Use this area`, or `No thanks`. The station name is read from the top of the screen by itself.

A long work order goes past the bottom of the screen. An amber card, **Scroll down and read again**, then says that **TOTAL COST** and **PROCESSING TIME** were not read. Scroll the work order down and press `Read more rows`: the new rows are added to the ones already read. A long order can take three or four reads. This works with a framed area too.

![The refinery window asking for another read of a long work order](screens/client-refinery-more.png)

If no work order is found, or its title or materials table is missing, nothing is saved. A red card, **Frame the work order**, says what was missing. Move closer or turn to the terminal, and press `F8` again.

![The refinery window when it found no work order](screens/client-refinery-guide.png)

To frame it by hand, press `Pick area` there, or go to `Settings` › `Screen reading` › **Refinery order area** › `Frame area`. Drag from the **WORK ORDER** title down to **TOTAL COST** and **PROCESSING TIME**, with the whole materials table inside.

If the panel later moves out of your area, for example after a resolution change, the client finds it on the whole screen once and asks **Use where the work order is now?**

## Read mining scans

![The scan window](screens/client-scan.png)

Press `F7`, or switch on the scan window under overlays. Opening the scan window starts everything: it switches screen reading on if it is off, then the live scan. While it runs, the client watches the signature badge near the middle of the screen and reads it about once a second. Ping a rock in scan mode and the scan window names the mineral, or the cluster, with its share, resistance and quality band.

On an open scan window, `F7` turns the live scan off and on, like the `Live: on` button in the window. Closing the window ends the live scan. Screen reading stays on, because `F8` uses it too.

### When the scan cannot start

![The scan window when screen capture is off](screens/client-scan-setup.png)

If screen capture cannot start, the scan window shows **Screen capture is off** and the one step that fixes it:

- **Windows, first time:** choose the game's window in the list and press `Start scanning`. The choice is remembered, so the next time the scan starts as soon as the window opens.
- **Windows, the last window failed** (the game was closed, for example): press `Start scanning` again, or choose the window in `Settings` › `Screen reading`. The reason is shown in red.
- **Linux:** press `Start scanning`, then pick the game's window in your desktop's dialog. The choice is remembered.

A scan window left open when the client quit comes back at start-up, but waits for `Start scanning`.

If no scan area is framed, the window says the badge is looked for mid-screen. If the badge shows somewhere else on your screen, press `Frame area` and drag across its spot. The client also reads the space around it, because the badge moves with the contact.

To change the area later, go to `Settings` › `Screen reading` › **Scan signature area**: `Frame again` replaces it, and `Clear` goes back to mid-screen.

Ground deposits and debris carry only their size in the signature: the mineral follows from where you are.

## Help improve the reader

Testers can press `F9` to send the game's frame to [Scan training](training). In `Settings` › `Screen reading`, `Share F8 refinery reads` also sends the refinery panels you read. It is off by default.
