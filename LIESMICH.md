# Tarkov Wiki Board

Die [Escape-from-Tarkov-Wiki](https://escapefromtarkov.fandom.com/) als endloses
Inventar-Raster für den zweiten Bildschirm. Öffne mehrere Quests gleichzeitig, ordne ihre
Teile wie Gegenstände im Stash an, färbe und beschrifte sie, und leg die interaktive Karte
daneben.

**[Setup herunterladen](https://github.com/xXPBSXx/Tarkov-Wiki-Board/releases/latest)** ·
[Schnellstart](#schnellstart) · [Beispiele](#beispiele) · [Anleitungen](#anleitungen) ·
[Bedienung](#bedienung) · [Hilfe](#hilfe) · [Unterstützen](#unterstützen) · [English](README.md)

![Zwei Quests auf farbigen Flächen, die interaktive Karte von Customs und eine Liste für den nächsten Raid](docs/board.png)

- **Jede Wiki-Seite zerfällt in Elemente**: Ziele, Guide, Belohnungen, Tabellen und Bilder, alle einzeln verschiebbar
- **Interaktive Karten aller 13 Maps** mit Ausgängen, Spawns, Schlüsseln, Stashes und Fotos
- **Einheitliche Kacheln**, die lückenlos aneinander passen, und ein Knopf zum Aufräumen
- **Alles bleibt**: Nach einem Neustart sieht das Board genau so aus wie vorher

Das Programm selbst ist auf Englisch, wie die Wiki.

## Installieren

1. `Tarkov-Wiki-Board-….msi` von der [Release-Seite](https://github.com/xXPBSXx/Tarkov-Wiki-Board/releases/latest) herunterladen.
2. Starten. Es braucht Windows 10 oder 11 (64 Bit), aber keine Administratorrechte.
3. Zeigt Windows „Der Computer wurde durch Windows geschützt“, wähle „Weitere
   Informationen“ → „Trotzdem ausführen“. Windows fragt, weil das Setup nicht signiert ist.

Lieber ohne Setup? `Tarkov-Wiki-Board-….zip` enthält dasselbe Programm: entpacken und
`Tarkov-Wiki-Board.exe` starten.

### Ist der Download sicher?

Manche Virenscanner verdächtigen unsignierte Programme grundsätzlich. Du musst mir nicht einfach
glauben:

- **Öffentlich gebaut.** Seit Version 1.0.2 baut [GitHub](https://github.com/xXPBSXx/Tarkov-Wiki-Board/actions)
  jedes Release direkt aus dem Code in diesem Repository, nicht mein Computer.
- **Nachprüfbar.** Mit der [GitHub CLI](https://cli.github.com) kannst du prüfen, dass deine
  Datei genau die dort gebaute ist:

      gh attestation verify Tarkov-Wiki-Board-1.0.2.msi -R xXPBSXx/Tarkov-Wiki-Board

- **Oder [selbst bauen](#bauen).**

## Schnellstart

1. **Suchen**: `Strg+F` drücken, den Namen einer Quest, eines Gegenstands oder einer Map
   eintippen, `Enter`. Die Seite landet als Block aus Elementen im Raster.
2. **Umsehen**: mit `W` `A` `S` `D` bewegen, mit dem Mausrad zoomen.
3. **Anordnen**: ein Element greifen und irgendwo loslassen. Es rutscht auf den nächsten
   freien Platz.
4. **Ausmisten**: Was du nicht brauchst, entfernst du mit dem Kreuz oder `Entf`.
5. **Schließen**, wann du willst. Gespeichert wird laufend.

![Die Suche mit ihren Treffern](docs/search.png)

## Beispiele

### Zwei Quests, ein Raid

So ist das Bild ganz oben entstanden:

1. `Passion for Ergonomics` und `Operation Aquarius` öffnen. Beide spielen auf Customs.
2. Den Pinsel anklicken, Rot wählen und über die erste Quest ziehen, dann Blau über die
   zweite.
3. „T“ anklicken, dann den freien Platz über einer Quest, und den Namen des Händlers
   eintippen.
4. Karten-Knopf → „On the grid“ → „Customs“.
5. Daneben eine gelbe Fläche mit Texten: was mit muss und wohin zuerst.

> [!TIP]
> Eine ganze Quest verschiebst du so: Rechtsklick auf eines ihrer Elemente → „Select whole
> page“, dann ein beliebiges davon ziehen.

### Welche Tür öffnet dieser Schlüssel?

1. In der Quest den Link `Dorm room 206 key` anklicken. Die Seite des Schlüssels kommt
   daneben ins Raster.
2. In der Liste der Karte `dorm room 206` ins Feld „Search markers“ tippen.
3. Den Treffer anklicken. Die Karte markiert die Tür und zeigt, welchen Schlüssel sie
   braucht.

![Die Tür von Dorm Room 206, markiert auf der Karte von Customs](docs/key.png)

### Nur Stashes und Ausgänge

1. Oben in der Liste „Hide all“ anklicken.
2. „PMC“ unter „Extractions“ und „Cache“ unter „Loot Containers“ einschalten.
3. Einen Marker anklicken, um ein Foto der Stelle zu sehen. Ein Klick aufs Foto vergrößert
   es.

![Customs nur mit den Stashes und PMC-Ausgängen, dazu das Foto eines Stashes](docs/stash.png)

### Eine Waffe für Mechanic bauen

`Gunsmith - M4A1` öffnen. Die verlangten Werte, die Einkaufsliste mit Händler und
Loyalitätsstufe und die Bilder der fertigen Waffe liegen nebeneinander. Jedes Teil in der
Liste ist ein Link zu seiner eigenen Seite.

![Die Quest Gunsmith M4A1 mit Einkaufsliste und fertiger Waffe](docs/weapon.png)

### Die Karte auf einem eigenen Bildschirm

1. Karten-Knopf → „In its own window“ → „Lighthouse“.
2. Das Fenster auf einen anderen Bildschirm ziehen. Nach einem Neustart ist es wieder dort.
3. Die Stecknadel hält es über anderen Fenstern.

<img src="docs/window.png" width="600" alt="Lighthouse als interaktive Karte im eigenen Fenster">

## Anleitungen

### Mit Farben gruppieren

Den Pinsel anklicken, eine Farbe wählen und über das Raster ziehen. Mit gedrückter
`Strg`-Taste entfernst du Farbe, `Esc` beendet das Färben. Oder Rechtsklick auf ein Element
und dort eine Farbe wählen: Das färbt die Felder darunter.

<img src="docs/colour.png" width="700" alt="Die Fläche einer Quest wird gefärbt">

### Eigene Texte schreiben

„T“ anklicken, dann die Stelle für den Text. Größe, Farbe und Hintergrund stehen in der
Leiste darüber. `Strg+Enter` oder ein Klick daneben beendet die Eingabe, ein Doppelklick
öffnet den Text wieder.

<img src="docs/text.png" width="420" alt="Ein Text wird ins Raster geschrieben">

### Aufräumen

Der Kachel-Knopf gibt allem einheitliche Größen und schließt die Lücken. Jede Seite bleibt
ein eigener Block, und was auf einer Farbe liegt, bleibt dort. Sind mehrere Elemente
markiert, werden nur diese aufgeräumt. Gefällt es dir nicht, hilft `Strg+Z`.

![Dieselbe Quest vor und nach dem Aufräumen](docs/tidy.png)

### Größe ändern

An der Ecke unten rechts ziehen. Die Größe ändert sich in ganzen Kacheln, mit `Umschalt`
feldweise. Ein Doppelklick auf die Ecke passt das Element an seinen Inhalt an. Lange
Tabellen scrollst du mit `Umschalt` + Mausrad.

### Das Menü eines Elements

Ein Rechtsklick zeigt Farben und Aktionen für das Element oder für seine ganze Seite.

<img src="docs/menu.png" width="600" alt="Das Menü eines Elements">

### Die interaktive Karte

| In der Liste | Wirkung |
|---|---|
| Auge | blendet eine Kategorie oder eine ganze Gruppe ein und aus |
| Pfeil vor einer Kategorie | listet ihre Marker, ein Klick springt hin |
| „Show all“ / „Hide all“ | alles auf einmal |
| „Search markers“ | findet Marker nach Namen |
| Pfeil am Rand der Liste | blendet die Liste aus, für mehr Platz |
| „Reset view“ | zurück zur Ansicht der Wiki |

Über die zwei Listen im Titel wechselst du die Map oder nimmst eines der gewöhnlichen
Kartenbilder der Wiki, etwa 2D- und 3D-Karten.

### Mehrere Boards

„+“ oben links legt ein weiteres Board an, zum Beispiel eines pro Händler oder Map. Ein
Doppelklick auf den Namen benennt es um, mit einem Rechtsklick lässt es sich löschen.

### Auf einen anderen Computer umziehen

Das Programm schließen und den Ordner `%LOCALAPPDATA%\Tarkov Wiki Board` auf dem anderen
Computer an dieselbe Stelle kopieren.

### Ohne Installation benutzen

`Tarkov-Wiki-Board-….zip` von der [Release-Seite](https://github.com/xXPBSXx/Tarkov-Wiki-Board/releases/latest)
entpacken. Sollen die Boards mitkommen, zum Beispiel auf einem USB-Stick, lege neben
`Tarkov-Wiki-Board.exe` einen Ordner `data` an. Dann speichert das Programm alles dort.

## Bedienung

| Aktion | So geht es |
|---|---|
| Wiki durchsuchen | `Strg+F`, mit den Pfeiltasten wählen, mit `Enter` öffnen |
| Kamera bewegen | `W` `A` `S` `D` oder Pfeiltasten, oder das leere Raster ziehen; rechte oder mittlere Maustaste überall |
| Zoomen | Mausrad |
| Alles zeigen | `Pos1` |
| Ein Element nah ansehen | Doppelklick, nochmals für zurück |
| Element verschieben | ziehen; am Fensterrand fährt die Kamera mit |
| Mehrere markieren | `Strg` + Klick, oder `Umschalt` + Ziehen über das leere Raster |
| Alles markieren | `Strg+A` |
| Größe ändern | Ecke unten rechts; `Umschalt` für einzelne Felder, Doppelklick zum Anpassen |
| In einem Element scrollen | `Umschalt` + Mausrad, oder sein Balken |
| Entfernen | Kreuz oder `Entf` |
| Rückgängig / wiederholen | `Strg+Z` / `Strg+Y` |
| Abbrechen, Färben oder Schreiben beenden | `Esc` |

## Hilfe

**Bilder fehlen.** Sie brauchen die
[Microsoft Edge WebView2 Runtime](https://go.microsoft.com/fwlink/p/?LinkId=2124703), die auf den
meisten Computern schon da ist. Texte gehen auch ohne.

**Ein Fenster fragt, ob ich ein Mensch bin.** Das ist die Prüfung der Wiki. Beantworte sie
einmal, dann geht es mit den Bildern von selbst weiter. Hast du das Fenster geschlossen,
klick auf die Meldung unten im Board.

**Die Wiki hat sich geändert.** Elemente bleiben so, wie sie beim Öffnen waren. Für den
neuen Stand: Rechtsklick → „Remove whole page“ und die Seite nochmals öffnen.

**Ich habe etwas aus Versehen entfernt.** `Strg+Z` drücken, oder die Seite nochmals öffnen:
Nur die fehlenden Elemente kommen dazu.

**Geht es ohne Internet?** Boards und alles, was du schon einmal geöffnet hast, ja. Neue
Seiten brauchen das Internet.

**Greift es ins Spiel ein?** Nein. Es ist ein Programm mit eigenem Fenster, das nur Inhalte
aus der Wiki lädt. Es liest und verändert nichts am Spiel.

**Wie aktualisiere ich?** Programm schließen und das neue Setup starten. Deine Boards
bleiben, auch wenn du das Programm deinstallierst. Willst du sie auch löschen, entferne den
Ordner `%LOCALAPPDATA%\Tarkov Wiki Board`.

Etwas anderes? [Schreib ein Issue](https://github.com/xXPBSXx/Tarkov-Wiki-Board/issues).

## Unterstützen

Das Programm ist kostenlos und bleibt es auch. Wenn es dir in deinen Raids hilft und du
meine Arbeit daran unterstützen möchtest, kannst du mir einen Kaffee ausgeben:

[![Auf Ko-fi unterstützen](https://ko-fi.com/img/githubbutton_sm.svg)](https://ko-fi.com/xxpbsxx)

Spenden sind freiwillig und schalten nichts frei. Ein Fehlerbericht oder eine Idee in den
[Issues](https://github.com/xXPBSXx/Tarkov-Wiki-Board/issues) hilft genauso.

## Bauen

    pwsh setup/build.ps1                              # Programm als Setup und ZIP nach target\setup
    cargo test --release                              # Bedienung, Seiten, Prüffenster
    cargo test --release --test board -- --ignored    # Suche in der echten Wiki

Nötig sind [Rust](https://rustup.rs) und [PowerShell 7](https://github.com/PowerShell/PowerShell).

## Hinweis

Ein Fanprojekt ohne Verbindung zu Battlestate Games oder Fandom. Das Programm lädt die
Inhalte beim Öffnen direkt aus der Wiki. Diese Inhalte, auch in den Bildern oben, stammen
von den Autoren der Wiki und stehen unter
[CC BY-NC-SA](https://www.fandom.com/licensing).
