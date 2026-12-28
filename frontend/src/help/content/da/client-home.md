# Klientens Hjem-side

Hjem er det, klienten åbner på. Den viser med det samme, om alt kører.

![Klientens Hjem-side](screens/client-home.jpg)

## Statusboksene

- **Servere:** Star Citizens tjenester, fra RSI's statusside. Rav med nedtælling, når der er meldt vedligehold.
- **Hjemmeside:** om StarBuddy-hjemmesiden, klienten er forbundet med, svarer, og hvem du er logget ind som. `Åbn` åbner den i browseren. Ikke forbundet: `Forbind` logger ind på starbuddy.uniteddanes.org med browseren; godkend koden, den viser. Rød med `Log ind`, når hjemmesiden ikke længere accepterer denne computer.
- **Game.log:** om logovervågningen kører, og hvor mange hændelser den har sendt i denne session. `Start` og `Stop` den her.
- **Skærm:** om skærmaflæsning er slået til. Raffinaderiaflæsning og scanning kræver det. Se [Skærmaflæsning](client-screen-reading).
- **Telemetri:** om spillets telemetri er forbundet, og hvor spillet siger, du er, og på hvilken shard. Rød, når spillet afviste adgangskoden; grå, når intet bruger den, med navigationsvinduet lukket, spilstatus ikke delt og Game.log-overvågningen slået fra. Se [Spillets telemetri](client-beacons).
- **StarLabels:** om klienten er forbundet til UnitedDanes' StarLabels og StarConfig, og til hvilken spilversion filerne blev installeret. `Forbind` åbner opsætningssiden på uniteddanes.org; tryk `Send til StarBuddy` der. Rav med `Installér`, når nye indstillinger venter. Se [StarLabels](starlabels).
- **Spilstatus:** om du deler din spilstatus med din hoved-org: om du spiller, hvor, i hvilket skib og på hvilken shard. Den er slået fra, indtil du trykker `Del`. Slår du den fra, glemmer hjemmesiden den med det samme.
- **StarBuddy:** klientens version, og hvornår den sidst kiggede efter en ny; det gør den selv hver halve time. `Tjek` kigger nu, og en nyere version viser opdateringsbanneret øverst, også et, du har lukket.

## Under boksene

- **Tracker:** et af vinduerne over spillet, vist her. Overskriften er en vælger: `Raffinaderiordrer`, `Blueprint-puljer`, `Indsamling` eller `Dine point`. Klienten husker dit valg og starter med raffinaderiordrer. `Åbn vindue` viser vinduet over spillet.
- **Seneste fra Game.log:** hvad spillet har logget i denne session: blueprints, missioner, raffinaderijob og rejser, og nedskydninger. En nedskydning er et skib, du ødelagde, eller dit skib, som en anden ødelagde. Nedskydninger vises med rødt og et dødningehoved. De bliver på din pc og sendes aldrig til serveren.
- **Vinduer over spillet:** alle overlay-vinduerne. Sæt flueben ved et for at åbne det over spillet, og fjern fluebenet for at lukke det. Se [Vinduer over spillet](client-overlays).

## Menuen

Til venstre: Hjem, Fremstil, Blueprints, Indsamling, Raffinaderi, Mit lager, Org, Værktøjer og Indstillinger. Se [Klientens sider](client-pages).

`?` ved siden af en sides navn åbner hjælpen til den i din browser, på klientens sprog.
