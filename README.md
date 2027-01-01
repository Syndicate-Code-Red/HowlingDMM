# HowlingDMM 1.0

[![Download HowlingDMM for Windows x64 (ZIP)](https://img.shields.io/badge/Download_for_Windows_x64-1.0.0-14806E?style=for-the-badge)](https://github.com/Syndicate-Code-Red/HowlingDMM/releases/download/v1.0.0/HowlingDMM-1.0.0-windows-x64-portable.zip) [![Support on Boosty](https://img.shields.io/badge/Support-Boosty-F15F2C?style=for-the-badge&logo=boosty&logoColor=white)](https://boosty.to/alohadawn)

Extract the ZIP and run `HowlingDMM.exe`. No installation required.

[Русский](README.ru.md) · [Changelog](CHANGELOG.md) · [HowlingVoid website](https://howlingvoid.org) · [Discord](https://discord.gg/qVHJ4AuW4C)

HowlingDMM is a Space Station 13 map editor for Windows x64. It reads BYOND projects and edits DMM and TGM maps. You can open several maps in tabs, copy rooms between them and review individual tile changes before saving.

![Relay with the type tree on the left and the tile inspector on the right](docs/images/en.png)

## Open a map

Click the flag at the top right of the [welcome screen](docs/images/welcome.png) or an open map to choose English, Russian, German, Polish, Spanish, Italian or Turkish. The editor remembers your choice. You'll need a graphics driver with DirectX 12 or Vulkan support.

Drop a `.dmm` file onto the editor. HowlingDMM looks for a `.dme` in the map's folder and its parent folders. If it finds several projects, pick the one that owns the map. You can inspect tile contents without a project and attach one later.

The portable build includes a small example map in `demo/Relay.dmm`. To open it from PowerShell, run the following command in the extracted folder.

```powershell
.\HowlingDMM.exe demo\Relay.dme demo\Relay.dmm
```

Press **Ctrl+Shift+O** to browse the project's maps. Type part of a path and press **Enter**, or select several maps. **Ctrl+Tab** switches tabs.

## Reuse a chair prefab

Let's place two chairs named `Navigator` on Relay.

1. Open Relay, press **F**, type `seat` and select `/obj/relay/seat`. If you already have a chair you like, hold **S** and click it to sample the chair and its overrides.
2. Press **Ctrl+I** and select **Prefab**. Set `name` to `"Navigator"`, including the quotes, and press **Ctrl+Enter**.
3. Close Variables and click two empty tiles. The **Prefabs** panel now shows ×2 next to `name = "Navigator"`.
4. To use the chair on another map, right-click the variant and choose **Save prefab**.

Press **V** to pick a direction or icon state. Relay's chair has only one view, so changing `dir` updates the variable without changing the sprite.

The **Prefabs** panel below the type tree lists every chair variant on the map. Click a variant to select it for placement, double-click to edit its variables, or right-click to find matching chairs.

To rename just one chair, right-click its tile and pick the chair from the list. Click **Variables…** in the inspector and check that **Map instance** is selected. An asterisk marks an override. **Reset** removes it.

[Variables window](docs/images/variables.png) · [Prefabs](docs/images/prefabs.png) · [Tile menu](docs/images/stack.png)

To replace a whole set of chairs, use the tile menu to find the type or match its exact overrides. Enter the replacement path and click **Preview**. Uncheck any chairs you want to keep, then click **Apply replacement**. **Ctrl+Z** undoes the batch in one step.

## Rooms

To copy a room once, press **3**, drag a selection and press **Ctrl+C**. Switch maps or Z levels, press **Ctrl+V**, rotate with **Ctrl+R** if needed, then click to place the room. A red outline means part of the room would fall outside the map.

To reuse the room later, select it and press **Ctrl+Shift+B**. Type a name and hit **Enter**. Press **P** to switch between Objects and Rooms. You can search the library by room name.

![Placing a bridge on Relay](docs/images/rooms.png)

**Room** pastes the entire fragment. If you've already laid out floors and areas, use **Objects only** to bring over just objects and mobs. Each click places a separate copy. **Ctrl+Z** removes the last one. **Esc** ends placement.

Right-click a card to pin it, export it as a DMM or archive it. **Alt+1…4** recall the first four pins. Archiving leaves the files on disk.

Use **Import DMM** to try the bridge, botany, consoles and storage examples in `demo/prefabs`. They use Relay's types. For your own project, import single-level maps whose types exist in that project.

## Erase an object and keep the floor

Hold **D** and check the path beside the pointer before clicking. Once the tile is clear of objects and mobs, another click resets the turf. Press **E** to keep the eraser active and **1** to switch back to the pencil.

[See the eraser target on Relay](docs/images/eraser.png)

The eraser skips hidden and locked layers. To reset just the area, leave only **Areas** checked above the map. **Alt+D** and a click clear every editable layer on the tile. One **Ctrl+Z** undoes the entire stroke.

The editor reads the default turf and area from `/world.turf` and `/world.area`. If it can't resolve them statically, it falls back to `/turf` and `/area`. Try this on a copy when opening a new project.

If area icons get in the way, switch them off in Layers. You can also hide borders or lock layers there. Right-click a branch in the type tree to hide it and its subtypes.

## Before you save

- **Ctrl+Shift+D** shows changes since the last save. Compare the old and new tile contents and revert individual edits.
- **F8** checks the map. If a sprite looks wrong, check the DMI path and `icon_state`. The editor reads DM files without running game code, so appearances set at runtime may differ.
- **Ctrl+Alt+S** saves a copy under a new name. The tab now points to the copy. **Ctrl+Shift+S** offers to save all changed maps.

To merge two branches, open your map and use the Review menu to choose the common base and the other version. All three maps must have the same dimensions. Resolve conflicts tile by tile and save the result separately.

## Controls

Scroll to zoom around the pointer. Pan with the middle mouse button or hold Space and drag with the left button. The arrow keys also pan the map. Hold **Shift** to move faster.

HowlingDMM uses the StrongDMM key bindings by default. Open the [command palette](docs/images/controls.png) with **Ctrl+Shift+P** to change a binding or switch to the HowlingDMM layout.

<details>
<summary>Keyboard shortcuts</summary>

| Keys                     | Action                                                      |
| ------------------------ | ----------------------------------------------------------- |
| 1 / B                    | Pencil                                                      |
| 2                        | Fill a rectangle. Hold Ctrl for an outline                  |
| Alt + click              | Replace while drawing with the pencil or rectangle          |
| 3 / M                    | Select a region. Drag inside it to move it                  |
| 4                        | Move an object. Start dragging with Shift for pixel offsets |
| S / D / R                | Hold to sample, erase or replace                            |
| I / E                    | Select the eyedropper or eraser                             |
| L / Shift+R / Shift+F    | Line, rectangle, flood fill                                 |
| F / Ctrl+I               | Search types or open Variables                              |
| V                        | Directions, icon states and saved prefabs                   |
| P / Ctrl+Shift+B         | Open Rooms or save the selection as a room                  |
| 5–9                      | First five saved prefabs                                    |
| Ctrl+D / Delete          | Deselect or clear selected tiles                            |
| Ctrl+X / Ctrl+C / Ctrl+V | Cut, copy, paste                                            |
| Ctrl+Z / Ctrl+Y          | Undo or redo                                                |
| Ctrl+1…4                 | Areas, turfs, objects, mobs                                 |
| Ctrl+Shift+0             | Show all layers                                             |
| PageUp / PageDown        | Change Z level                                              |
| Ctrl+0                   | Show the level below                                        |
| Ctrl+G / Ctrl+B          | Go to coordinates or add a bookmark                         |
| Alt+← / Alt+→            | Go back or forward                                          |
| Ctrl+F                   | Search the map. Press Enter to run the query                |
| F3 / Shift+F3            | Next or previous match                                      |
| Ctrl+O / Ctrl+N          | Open or create a map                                        |
| Ctrl+S / Ctrl+Alt+S      | Save or save a copy                                         |
| Ctrl+W / Ctrl+Shift+W    | Close the current tab or all tabs                           |
| Ctrl+Q                   | Quit                                                        |
| G / F11 / F5             | Grid, full canvas, reset panels                             |

With the pointer over Variables, **Ctrl+1…4** toggle field filters. In the project map picker, **Ctrl+A** adds all matches to the selection, **Ctrl+D** clears it and **Esc** stops the queue.

</details>

## Backups and recovery

Before replacing a map, HowlingDMM writes a temporary file, reads it back and checks the contents. Look for the previous version in `.howling-backups` next to the map.

After a crash, reopen the original map and choose a recovery point. If the file has changed on disk, save the recovered map separately. Save a copy straight away if the editor reports a journal error.

Settings, recovery journals and the recent file list live in `%LOCALAPPDATA%\HowlingDMM`. The `rooms` subfolder holds your rooms. If the graphics device fails while the journal is unavailable, the editor tries to write an emergency copy to `%TEMP%`. If the error message lists a path, move that file into your project.

HowlingDMM supports UTF-8 DMM and TGM files. Resizing or converting a map can produce a large Git diff. Check which tiles will fall outside the new bounds before cropping.

<details>
<summary>Build from source and run tests</summary>

Install stable Rust for MSVC x64, Visual Studio Build Tools with C++ support and the Windows SDK. Run these commands from the repository root.

```powershell
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
cargo build --release --locked
cargo run --release --locked --example portable
```

The executable goes to `target/release`. The last command builds the portable ZIP and writes checksums to `dist/SHA256SUMS.txt`.

The Relay UI tests require a Windows desktop at 100% scaling. Build the ZIP before running the portable test.

```powershell
cargo test --release --locked --features gui-test --test restart -- --ignored --test-threads=1
cargo test --release --locked --test gpu --test portable -- --ignored
```

The `byond` test looks for `dm.exe` on `PATH`. Set `BYOND_DM` to override the compiler path. The NebulaStation tests expect a local project copy in `local/project`.

[Benchmarks](docs/performance.md)

</details>

## License

HowlingDMM's code and original assets are licensed under the [GNU GPL version 3](LICENSE) (`GPL-3.0-only`). See `THIRD-PARTY.txt` in the portable ZIP for third-party library and font licenses.
