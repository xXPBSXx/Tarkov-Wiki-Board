# Tarkov Wiki Board

[Deutsch](LIESMICH.md)

The [Escape from Tarkov wiki](https://escapefromtarkov.fandom.com/) as an endless
inventory grid for your second screen: open several quests, arrange their parts freely,
colour and label them, with the interactive maps of the wiki next to them.

![A board with a quest and the interactive map of Customs](docs/board.png)

## Install

Download `Tarkov-Wiki-Board-Setup-….exe` from the
[latest release](https://github.com/xXPBSXx/Tarkov-Wiki-Board/releases/latest) and run it.
It needs Windows 10 or 11 (64-bit) and no administrator rights.

The setup is not signed, so Windows may show "Windows protected your PC". Continue with
"More info" → "Run anyway".

## Controls

| Action | How |
|---|---|
| Open a page | search at the top, click a result or press Enter (Ctrl+F jumps to the search) |
| Camera | WASD or arrow keys, or drag with the right or middle mouse button |
| Zoom | mouse wheel |
| Move an element | grab and drag it; the camera follows at the edge of the window |
| Resize | bottom right corner, in whole tiles (hold Shift for single cells); double-click it to fit |
| Tidy up | tile button: same sizes, no gaps; with several elements selected only those |
| Remove | cross or Del; a whole page through the right-click menu |
| Follow a link | click it, the page is added as a new block |
| Colour the grid | brush, pick a colour, drag; Ctrl removes colour |
| Text | "T", then click into the grid |
| Map | map button: on the grid or in its own window; change map and version with the lists in its title |
| Interactive map | version "Interactive": the eyes show and hide categories, the arrow in front lists their markers; click a marker for its description, click the photo to enlarge it |
| Several boards | "+" at the top left |
| Undo | Ctrl+Z / Ctrl+Y |

Everything is saved as you go, in `%LOCALAPPDATA%\Tarkov Wiki Board`. Updates leave that
folder alone, and uninstalling asks about it. If there is a folder named `data` next to the
exe, that one is used instead, so the program also runs without being installed.

If the wiki wants to check that you are human, a window with exactly that check appears.
Everything continues by itself afterwards.

## Build

    pwsh setup/build.ps1                              # program and setup, into target\setup
    cargo test --release                              # controls, pages, check window
    cargo test --release --test board -- --ignored    # search in the real wiki

This needs [Rust](https://rustup.rs) and [Inno Setup 6](https://jrsoftware.org/isinfo.php).

## Notice

A fan project, not affiliated with Battlestate Games or Fandom. The program loads the
content directly from the wiki when you open it; that content, also in the picture above, is licensed under
[CC BY-NC-SA](https://www.fandom.com/licensing). It does not read or change anything in
the game.
