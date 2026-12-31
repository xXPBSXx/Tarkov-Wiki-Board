# Tarkov Wiki Board

The [Escape from Tarkov wiki](https://escapefromtarkov.fandom.com/) as an endless
inventory grid for your second screen. Open several quests at once, arrange their parts
like items in your stash, colour and label them, and keep the interactive map next to them.

**[Download the setup](https://github.com/xXPBSXx/Tarkov-Wiki-Board/releases/latest)** ·
[Quick start](#quick-start) · [Examples](#examples) · [How to](#how-to) ·
[Controls](#controls) · [Help](#help) · [Support](#support) · [Deutsch](LIESMICH.md)

![Two quests on coloured areas, the interactive map of Customs and a list for the next raid](docs/board.png)

- **Every wiki page falls apart into elements**: objectives, guide, rewards, tables and pictures, each one movable
- **Interactive maps of all 13 locations** with exits, spawns, keys, stashes and photos
- **Uniform tiles** that fit together without gaps, and a button that tidies up
- **Everything stays**: after a restart the board looks exactly as you left it

## Install

1. Download `Tarkov-Wiki-Board-….msi` from the [latest release](https://github.com/xXPBSXx/Tarkov-Wiki-Board/releases/latest).
2. Run it. It needs Windows 10 or 11 (64-bit) and no administrator rights.
3. If Windows shows "Windows protected your PC", choose "More info" → "Run anyway".
   The setup is not signed, that is why Windows asks.

You would rather not run a setup? `Tarkov-Wiki-Board-….zip` contains the same program: unpack
it and start `Tarkov-Wiki-Board.exe`.

### Is the download safe?

Some virus scanners suspect unsigned programs in general. You do not have to take my word for it:

- **Built in public.** Since version 1.0.2, [GitHub](https://github.com/xXPBSXx/Tarkov-Wiki-Board/actions)
  builds every release directly from the code in this repository, not my computer.
- **Verifiable.** With the [GitHub CLI](https://cli.github.com) you can check that your file is
  exactly the one built there:

      gh attestation verify Tarkov-Wiki-Board-1.0.2.msi -R xXPBSXx/Tarkov-Wiki-Board

- **Or [build it yourself](#build).**

## Quick start

1. **Search**: press `Ctrl+F`, type the name of a quest, item or map, and press `Enter`.
   The page lands on the grid as a block of elements.
2. **Look around**: move with `W` `A` `S` `D`, zoom with the mouse wheel.
3. **Arrange**: grab an element and drop it somewhere. It goes to the next free place.
4. **Clean up**: remove what you do not need with the cross or `Del`.
5. **Close the program** whenever you like. Everything is saved as you go.

![The search with its hits](docs/search.png)

## Examples

### Two quests, one raid

The picture at the top was made like this:

1. Open `Passion for Ergonomics` and `Operation Aquarius`. Both are on Customs.
2. Click the brush, pick red and drag around the first quest, then blue around the second.
3. Click "T", then the free space above a quest, and type the name of the trader.
4. Click the map button → "On the grid" → "Customs".
5. Add a yellow area with texts next to it: what to bring, where to go first.

> [!TIP]
> To move a whole quest, right-click one of its elements → "Select whole page", then drag
> any of them.

### Which door does this key open?

1. Click the link `Dorm room 206 key` in the quest. The page of the key is added next to it.
2. In the list of the map, type `dorm room 206` into "Search markers".
3. Click the hit. The map marks the door and shows which key it needs.

![The door of dorm room 206 marked on the map of Customs](docs/key.png)

### Only stashes and exits

1. Click "Hide all" at the top of the list.
2. Switch on "PMC" below "Extractions" and "Cache" below "Loot Containers".
3. Click a marker to see a photo of the place. Click the photo to enlarge it.

![Customs with only the stashes and PMC exits, and the photo of a stash](docs/stash.png)

### Building a weapon for Mechanic

Open `Gunsmith - M4A1`. The required values, the shopping list with trader and loyalty
level, and the pictures of the finished weapon are next to each other. Every part in the
list is a link to its own page.

![The quest Gunsmith M4A1 with its shopping list and the finished weapon](docs/weapon.png)

### The map on its own screen

1. Click the map button → "In its own window" → "Lighthouse".
2. Drag the window to another screen. It is there again after a restart.
3. Click the pin to keep it on top of other windows.

<img src="docs/window.png" width="600" alt="Lighthouse as an interactive map in its own window">

## How to

### Group with colours

Click the brush, pick a colour and drag over the grid. Hold `Ctrl` while dragging to remove
colour. `Esc` ends colouring. You can also right-click an element and pick a colour there,
which colours the cells below it.

<img src="docs/colour.png" width="700" alt="Colouring the area of a quest">

### Write your own texts

Click "T" and then the place for the text. Size, colour and background are in the bar above
it. `Ctrl+Enter` or a click elsewhere finishes, a double-click edits it again.

<img src="docs/text.png" width="420" alt="Typing a text on the grid">

### Tidy up

The tile button gives everything uniform sizes and closes the gaps. Every page stays a block
of its own, and what lies on a colour stays there. With several elements selected, only those
are tidied up. If you do not like it, press `Ctrl+Z`.

![The same quest before and after tidying up](docs/tidy.png)

### Change sizes

Drag the bottom right corner. The size changes in whole tiles, with `Shift` in single cells.
A double-click on the corner fits the element to its content. Long tables scroll with
`Shift` + mouse wheel.

### Use the menu of an element

A right-click opens colours and actions for the element or for its whole page.

<img src="docs/menu.png" width="600" alt="The menu of an element">

### Use the interactive map

| In the list | What it does |
|---|---|
| Eye | shows or hides a category or a whole group |
| Arrow in front of a category | lists its markers, a click jumps to one |
| "Show all" / "Hide all" | everything at once |
| "Search markers" | finds markers by name |
| Arrow at the edge of the list | hides the list, for more room |
| "Reset view" | back to the view of the wiki |

The two lists in the title switch to another location or to one of the ordinary map pictures
of the wiki, such as 2D and 3D maps.

### Keep several boards

"+" at the top left adds a board, for example one per trader or location. Double-click the
name to rename it, right-click it to delete the board.

### Move to another computer

Close the program and copy the folder `%LOCALAPPDATA%\Tarkov Wiki Board` to the same place on
the other computer.

### Use it without installing

Unpack `Tarkov-Wiki-Board-….zip` from the [latest release](https://github.com/xXPBSXx/Tarkov-Wiki-Board/releases/latest).
To carry your boards along, for example on a USB stick, create a folder named `data` next to
`Tarkov-Wiki-Board.exe`. The program then keeps everything in there.

## Controls

| Action | How |
|---|---|
| Search the wiki | `Ctrl+F`, choose with the arrow keys, open with `Enter` |
| Move the camera | `W` `A` `S` `D` or arrow keys, or drag the empty grid; right or middle mouse button anywhere |
| Zoom | mouse wheel |
| Show everything | `Home` |
| Look at one element closely | double-click, again to go back |
| Move an element | drag it; at the edge of the window the camera follows |
| Select several | `Ctrl` + click, or `Shift` + drag over the empty grid |
| Select everything | `Ctrl+A` |
| Change the size | bottom right corner; `Shift` for single cells, double-click to fit |
| Scroll inside an element | `Shift` + mouse wheel, or its scroll bar |
| Remove | cross or `Del` |
| Undo / redo | `Ctrl+Z` / `Ctrl+Y` |
| Cancel, end colouring or typing | `Esc` |

## Help

**Pictures are missing.** They need the
[Microsoft Edge WebView2 Runtime](https://go.microsoft.com/fwlink/p/?LinkId=2124703), which most
computers already have. Texts work without it.

**A window asks whether I am human.** That is the check of the wiki. Answer it once and the
pictures continue by themselves. If you closed the window, click the message at the bottom
of the board.

**The wiki has changed.** Elements stay as they were when you opened them. For the current
version, right-click → "Remove whole page" and open the page again.

**I removed something by mistake.** Press `Ctrl+Z`, or open the page again: only the missing
elements are added.

**Does it work offline?** Boards and everything you have opened before do. New pages need the
internet.

**Does it touch the game?** No. It is a program with its own window that only loads content
from the wiki. It does not read or change anything in the game.

**How do I update?** Close the program and run the new setup. Your boards stay, also
when you uninstall the program. To delete them too, remove the folder
`%LOCALAPPDATA%\Tarkov Wiki Board`.

Something else? [Open an issue](https://github.com/xXPBSXx/Tarkov-Wiki-Board/issues).

## Support

The program is free and stays free. If it helps you in your raids and you would like to
support my work on it, you can buy me a coffee:

[![Support me on Ko-fi](https://ko-fi.com/img/githubbutton_sm.svg)](https://ko-fi.com/xxpbsxx)

Tips are voluntary and do not unlock anything. A bug report or an idea in the
[issues](https://github.com/xXPBSXx/Tarkov-Wiki-Board/issues) helps just as much.

## Build

    pwsh setup/build.ps1                              # program as setup and zip, into target\setup
    cargo test --release                              # controls, pages, check window
    cargo test --release --test board -- --ignored    # search in the real wiki

This needs [Rust](https://rustup.rs) and [PowerShell 7](https://github.com/PowerShell/PowerShell).

## Notice

A fan project, not affiliated with Battlestate Games or Fandom. The program loads the
content directly from the wiki when you open it. That content, also in the pictures above,
comes from the contributors of the wiki and is licensed under
[CC BY-NC-SA](https://www.fandom.com/licensing).
