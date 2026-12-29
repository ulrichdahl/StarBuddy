# Beacons i klienten

Klienten kan læse, hvor du er i spillet, og føre dig tilbage til et sted, du har markeret, som en GPS i bilen. Et markeret sted er en *beacon*.

## Før du går i gang

1. Åbn konsollen i spillet med `` ` `` og skriv `r_DisplayInfo 2`, eller lad klienten tilføje det til `user.cfg` (se *Spilindstillinger* nedenfor). Debugteksten i hjørnet skal vise linjen `CamDir`, der siger, hvilken vej du vender, og `Zone`-linjerne med din position.
2. Slå skærmaflæsning til i klienten (`F10`). Se [Skærmaflæsning](client-screen-reading).
3. Åbn navigationsvinduet: sæt hak i `Navigation` under **Vinduer over spillet** på Hjem, eller giv `Navigationsvindue` en tast i `Indstillinger` › `Genvejstaster`.

Vinduet siger, hvad der mangler, når det ikke kan læse en position, for eksempel når r_DisplayInfo er slået fra.

## Sæt en beacon

Tryk `Set beacon here` i navigationsvinduet (vinduet er kun på engelsk endnu). Det foreslår et navn efter stedet, spillet viser, plus et nummer, for eksempel `Area18 #2`: ret det, hvis du vil, sæt flueben i `Share with my org` for at lade dine org-kammerater bruge den, og tryk `Save beacon`. Tasten `Sæt beacon` gemmer en med det samme med det foreslåede navn. Du kan omdøbe, dele og slette dine beacons bagefter under `My beacons` i vinduet eller på hjemmesidens side [Beacons](beacons).

## Styr mod en beacon

Vælg en beacon på listen: dine egne og dem, dine org-kammerater deler. Listen følger hjemmesiden inden for 15 sekunder: omdøber eller flytter en kammerat en beacon, du styrer mod, følger vinduet med; sletter de den eller holder op med at dele den, slipper vinduet den og siger det. Vinduet viser en radar som den i et skibs cockpit:

- skiven er det plan, du flyver i, og dens top er der, hvor du kigger: næsen, når du sidder i et skib, den vej du vender til fods;
- beaconen står på en stilk over eller under skiven med, hvor mange meter op eller ned den er;
- uden for radarens rækkevidde venter den på kanten med en vinkel for over eller under: drej, til den er i toppen;
- rækkevidden følger selv afstanden, ned til 100 m, når du kommer tæt på (`auto` ved rækkevidden). Klik på radaren for i stedet at låse den på 100 m, 300 m, 1 km, 2,5 km eller 5 km, og klik videre rundt for at komme tilbage til `auto`.

Under radaren står afstanden, hvilken vej du skal dreje (`Turn right 32°, pitch down 6°` eller `Straight ahead`), og hvor tæt din nuværende kurs går forbi beaconen, og hvornår (`On this course you pass 85 m from it in 3 s`). Styr, til det tal er lille.

Vinduet ved, hvilken vej du vender, fra linjen `CamDir`. På en planet eller måne lærer det først, hvordan planeten drejer, hvilket tager omkring et minut der første gang; derefter husker klienten det. Indtil da viser en pil fra skibets kompas vejen, når du sidder i et skib i atmosfæren med spillets telemetri (se nedenfor) slået til. En beacon på en planet, måne eller et Lagrange-punkt, du ikke er nær, siger det med navnet fra stjernekortet (ArcCorp, Ita, ARC L2): flyv derhen for at få vejvisning.

En beacon på en planet eller måne drejer med den, så en beacon ved en landingszone bliver ved landingszonen, mens planeten drejer. En beacon i rummet bliver liggende i stjernesystemet.

## Org-kammerater på radaren

Sæt flueben ved **Share my position with org mates in the same zone** i navigationsvinduet. Kammerater i din hoved-org, der også har sat det, vises på radaren, mens I er på samme shard og i samme zone (samme planet, måne, Lagrange-punkt eller stykke rum): grønne, mens de er oppe, røde og blinkende, mens de er nede, grå, når de er døde. Når en kammerat går ned, blinker radaren rødt, og navnet står øverst på listen under den med afstanden. Radaren viser kammerater, også uden en beacon.

Nede kræver, at spillets telemetri er slået til (se nedenfor) hos den, der er nede. Positioner går kun gennem hjemmesiden, mens fluebenet er sat, hvert sekund, mens en kammerat er tæt på, ellers hvert femte sekund, og gemmes i tyve sekunder: ingen historik.

## Administrér dine beacons

Tryk `My beacons` nederst i vinduet for at se de beacons, du har gemt:

- **Omdøb:** klik på navnet, skriv, og tryk `Enter` eller `Save`. `Escape` beholder det gamle navn.
- **Del:** sæt flueben i `Shared` for at lade dine org-kammerater styre mod det; fjern det for at stoppe delingen.
- **Slet:** tryk `×` og derefter `Delete?` for at bekræfte.

Dine org-kammeraters beacons er deres at ændre. Eksport og import af beacons sker på hjemmesidens side [Beacons](beacons). Tryk `Done` for at lukke listen.

## Spillets telemetri

Star Citizen kan dele noget af det, du ser i spillet, med programmer på din egen computer. Slå det til i spillet under `Options` › `Comms, FOIP, VR & Head Tracking` › `Game Telemetry`, eller lad klienten tilføje det til `user.cfg` (se nedenfor). Slå også `Game Telemetry Debug Info` til: det tilføjer shardet. Når det er slået til, får klienten:

- skibets kompaskurs i en planets atmosfære, så du får vejvisning, før vinduet har lært, hvordan planeten drejer,
- spillets egen fart, mens du sidder i et skib, mere præcis end den, der regnes ud fra positionen, og om du er i quantum travel,
- hvor du er, med spillets eget navn (`ARC-L2 Lively Pathway Station`), shardet og skibet, du flyver, til dine org-kammerater og en ny beacons navn,
- om du er nede, til dine org-kammerater,
- hvor et quantum-spring førte dig hen, til orgens rejserangliste: fra 5.0 navngiver spillets log kun destinationen med et nummer, der skifter fra server til server. Telemetrien giver det rigtige sted; uden den tæller springet stadig, med grundpoint for et ukendt system.

Selve positionen kommer stadig fra `r_DisplayInfo`: telemetrien har ingen koordinater. Uden telemetrien kommer stedet fra skærmen og shardet fra spillets log som før.

Spillet deler det kun med programmer, der kender dets adgangskode. Klienten læser selv adgangskoden fra spillets indstillinger, så du skal ikke gøre noget. Virker det ikke, så kopiér den med `Game Telemetry Passphrase` i spillets indstillinger og indsæt den under `Indstillinger` › `Spilinstallation` › `Adgangskode til telemetri`, som også viser, om klienten er forbundet. Trykker du `Regenerate` i spillet, finder klienten selv den nye; en, du har indsat, skal indsættes igen.

## Spilindstillinger

Klienten spørger én gang på Hjem, om den skal tilføje to linjer til spillets `user.cfg`. Sæt flueben ved dem, du vil have:

- **Positionstekst:** `r_DisplayInfo = 2`, så debugteksten er der fra start, og du ikke skal skrive det i konsollen. Trin 2 tilføjer linjen `CamDir`, som radaren skal bruge. Et trin på 3 eller mere, du selv har sat, beholdes.
- **Spillets telemetri:** `server.game.telemetry.enabled = 1` og `server.game.telemetry.debug.displayinfo = 1`, til kursen, farten, stedet og shardet ovenfor. Spillet deler den kun med din egen computer. 4.10-linjen `grpc.client.server.enabled` tages ud.

Du kan ændre dine svar under `Indstillinger` › `Spilinstallation` › `Spilindstillinger til navigationsvinduet`. Klienten holder linjerne i `user.cfg`, også når StarConfig fra United Danes skriver den fil. Spillet læser `user.cfg`, når det starter, så genstart spillet efter en ændring.

## Shards

Hver gruppe af spilservere (*shard*) har sin egen kopi af universet. Et steds koordinater er de samme på alle shards, men det, spillere har efterladt der, er ikke: et skib, en kasse eller et vragsted findes kun på den shard, det var på. En beacon, der er sat på en anden shard, viser en advarsel, og du kan stadig styre mod den. En beacon i et andet stjernesystem giver ingen vejvisning.

Vinduet viser din shard og beaconens med region og nummer, for eksempel `EUW1B 050`; peg på det for at se hele det id, spillet forbinder med (`pub_euw1b_13459838_050`). `My beacons` viser det for hver beacon. Id'et kommer fra spillets log eller telemetri. En beacon, der er sat med en ældre klient, har intet id og viser det kun, mens du er på dens shard.

Klienten fortæller hjemmesiden, hvilken shard du er på, så siden [Beacons](beacons) kan markere beacons på andre shards.
