# Vinduer over spillet

Klienten kan ligge over spillet, så du ikke behøver at Alt+Tabbe ud af Star Citizen.

## Selve StarBuddy

`Insert` viser og skjuler StarBuddy. I `Indstillinger` › `Generelt` vælger **Åbn StarBuddy som**:

- **Overlay:** over spillet uden ramme. Genvejstasten viser og skjuler den, og den bliver, hvor du sætter den.
- **Vindue:** et almindeligt vindue, du skifter til med Alt+Tab.

Når spillet ikke kører, åbner StarBuddy altid som vindue.

## De små vinduer

![Overlay-vinduer](screens/client-overlays.jpg)

| Vindue | Viser | Standardtast |
| --- | --- | --- |
| Status | Star Citizens tjenester: grøn, når alt er fint, rav med nedtælling til vedligehold. I 30 sekunder efter en nedskydning bliver det rødt med et dødningehoved og viser skibet og spilleren i stedet, og det åbner, hvis det var lukket. Med spillets telemetri slået til holder det også øje med din hjelm: ude i EVA, eller i luft, der ikke kan indåndes, uden hjelm på, viser det et kæmpe blinkende `HJELM!` og åbner, til hjelmen er på | `F6` |
| Scanning | Hvad stenen, du har scannet, indeholder | åbner med `F7` |
| Raffinaderiordre | Ordren, der blev læst ved terminalen | åbner med `F8` |
| Blueprint-puljer | De puljer, du følger, og hvad der mangler i hver. Åbn en pulje for at se dens missioner, laveste rang først: de planeter, hver mission tilbydes på, den laveste rang hos opdragsgiveren, den kræver, og det omdømme, den giver: XP hos opdragsgiveren og for nogle også hos deres laug. Udbetalingen i aUEC vises ikke: spillet regner den ud, når det tilbyder missionen. Missioner, der er skrevet ind i spillet, men ikke er på missionstavlen endnu, samles i én linje nederst. Over puljerne viser **Nedkøling** hver mission, du har gennemført, som spillet nu holder tilbage et stykke tid, fulgt eller ej, med tiden til den kan tages igen. Hvor spillet giver et spænd, bliver den gul med `måske klar`, når det tidligste tidspunkt er passeret, og grøn med `Klar igen`, når det seneste er. En puljes mission på nedkøling siger det under sit navn. `Klar igen` står i 15 minutter, og så forsvinder den. Ventetiderne kommer fra spillets filer og regnes fra, da missionen sluttede | ingen |
| Indsamling | Din indkøbsliste | ingen |
| Raffinaderiordrer | Dine åbne ordrer, de færdige først med grøn ramme. Hver fyldes op, mens den raffineres, med station, tid tilbage, malm og samlet udbytte | ingen |
| Dine point | Dine point denne måned og din orgs placering | ingen |
| Navigationsvindue | Retning, afstand og ankomsttid til en beacon. Se [Beacons i klienten](client-beacons) | ingen |

Åbn og luk dem fra **Vinduer over spillet** på Hjem, eller giv hvert sin tast i `Indstillinger` › `Genvejstaster`. Én tast mere kan skjule alle åbne vinduer og vise dem igen.

Hvert vindue har knapper øverst: placering (frit eller fast ved en kant), gennemsigtighed, fold sammen og luk.

## Genvejstaster

![Indstillinger › Genvejstaster](screens/client-settings-hotkeys.jpg)

| Tast | Gør |
| --- | --- |
| `Insert` | Vis eller skjul StarBuddy |
| `F6` | Vis eller skjul statusvinduet |
| `F7` | Start eller stop aflæsning af scanningssignaturer |
| `F8` | Læs raffinaderiordren på skærmen |
| `F9` | Send et skærmbillede til scanningstræning (kun testere) |
| `F10` | Slå skærmaflæsning til eller fra |

Du skifter en tast i `Indstillinger` › `Genvejstaster`: klik på den og hold den nye kombination nede. `Nulstil alle genveje` sætter alle taster tilbage. `Indstillinger` › `Fejlsøgning` viser, hvilken tast der sidst nåede StarBuddy, hvilket hjælper, når en tast ikke ser ud til at virke. Se [Fejlfinding](troubleshooting).
