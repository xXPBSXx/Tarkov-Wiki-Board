# Tarkov Wiki Board

[English](README.md)

Die [Escape-from-Tarkov-Wiki](https://escapefromtarkov.fandom.com/) als endloses
Inventar-Raster für den zweiten Bildschirm: mehrere Quests öffnen, ihre Teile frei
anordnen, einfärben und beschriften, daneben die interaktiven Karten der Wiki.

![Board mit einer Quest und der interaktiven Karte von Customs](docs/board.png)

## Installieren

`Tarkov-Wiki-Board-Setup-….exe` von der
[Release-Seite](https://github.com/xXPBSXx/Tarkov-Wiki-Board/releases/latest) laden und
starten. Es braucht Windows 10 oder 11 (64 Bit), aber keine Administratorrechte.

Das Setup ist nicht signiert. Windows zeigt deshalb eventuell „Der Computer wurde
durch Windows geschützt“; weiter geht es über „Weitere Informationen“ →
„Trotzdem ausführen“.

## Bedienung

| Aktion | Bedienung |
|---|---|
| Seite öffnen | oben suchen, Treffer anklicken oder Enter (Strg+F springt ins Suchfeld) |
| Kamera | WASD oder Pfeiltasten, rechte/mittlere Maustaste ziehen |
| Zoom | Mausrad |
| Element verschieben | greifen und ziehen; am Fensterrand fährt die Kamera mit |
| Größe ändern | Ecke unten rechts, in ganzen Kacheln (mit Umschalt feldweise); Doppelklick darauf passt sie an |
| Aufräumen | Kachel-Knopf: gleiche Größen, keine Lücken; mit mehreren markierten Elementen nur diese |
| Entfernen | Kreuz oder Entf; ganze Seite über Rechtsklick |
| Link öffnen | anklicken, die Seite kommt als neuer Block dazu |
| Raster färben | Pinsel, Farbe wählen, ziehen; Strg entfernt Farbe |
| Text | „T“, dann ins Raster klicken |
| Karte | Karten-Knopf: im Raster oder als eigenes Fenster; Map und Version wechseln über die Listen im Titel |
| Interaktive Karte | Version „Interactive“: Augen blenden Kategorien ein und aus, der Pfeil davor listet ihre Marker; Marker anklicken zeigt die Beschreibung, Klick auf das Foto vergrößert es |
| Mehrere Flächen | „+“ oben links |
| Rückgängig | Strg+Z / Strg+Y |

Elemente sind immer ganze Kacheln groß (eine Kachel = 8 × 5 Felder), damit sie
lückenlos aneinander passen. Beim Aufräumen bleibt jede Seite ein eigener Block,
und was auf einer Farbe liegt, bleibt dort. Eigene Texte weichen nur aus, wenn
der Platz sonst nicht reicht.

Alles wird laufend gespeichert, und zwar in `%LOCALAPPDATA%\Tarkov Wiki Board`.
Updates lassen den Ordner in Ruhe, die Deinstallation fragt danach. Liegt neben der
exe ein Ordner `data`, wird stattdessen dieser benutzt; so läuft das Programm auch
ohne Installation.

Will die Wiki prüfen, ob ein Mensch davor sitzt, erscheint ein Fenster mit
genau dieser Prüfung. Danach geht es von selbst weiter.

## Bauen

    pwsh setup/build.ps1                              # Programm und Setup nach target\setup
    cargo test --release                              # Bedienung, Seiten, Prüffenster
    cargo test --release --test board -- --ignored    # Suche in der echten Wiki

Nötig sind [Rust](https://rustup.rs) und
[Inno Setup 6](https://jrsoftware.org/isinfo.php).

## Hinweis

Ein Fanprojekt ohne Verbindung zu Battlestate Games oder Fandom. Das Programm lädt die
Inhalte beim Öffnen direkt aus der Wiki; sie stehen, auch im Bild oben, unter
[CC BY-NC-SA](https://www.fandom.com/licensing). Es liest und verändert nichts am Spiel.
