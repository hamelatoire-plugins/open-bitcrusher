---
status: accepted (built)
---

# User presets are JSON files in a per-user folder, handled by a module every plugin copies

Users can save the current settings as a preset of their own, load it later from the same menu as the factory presets ([ADR 0013](0013-factory-presets-in-the-editor.md)), and delete it. All of it is in `src/user_presets.rs`, which has nothing specific to Open Bitcrusher: the plugin passes in its name, its CLAP ID, the parameters a preset leaves alone (`presets::KEPT`) and its factory presets. Every Hamelatoire plugin copies that file unchanged, since the plugins share no crate. The design is the same as Open Lo-fi's ADR 0016 (`docs/adr/0016-user-presets.md` in the open-lofi repository), and the module is the same file.

## Where the files go

One file per preset, `<name>.json`, in:

| System  | Folder                                                    |
| ------- | --------------------------------------------------------- |
| Windows | `Documents\Hamelatoire\Open Bitcrusher\Presets`           |
| Linux   | `~/Documents/Hamelatoire/Open Bitcrusher/Presets` (the XDG documents folder, else `~/.local/share`) |
| macOS   | `~/Library/Audio/Presets/Hamelatoire/Open Bitcrusher/Presets` |

The editor's Folder button opens the folder in the file manager.

## The file

```json
{
  "format": 1,
  "plugin": "com.hamelatoire.bitcrusher",
  "name": "My Crush",
  "values": { "bits": 8.0, "downsample": 4.0, "mix": 0.5, "output": 0.0 }
}
```

- `values` has every parameter, by its `#[id]`, in plain units (switches 0 or 1, choices by their index), the same form as the factory presets. Plain values stay meaningful if a range changes.
- The file name is the preset's name in the menu. `plugin` is the CLAP ID, so a file in another plugin's folder is skipped.

## Compatibility and behaviour

- Unknown IDs are ignored; missing IDs go back to their default. Unknown fields are ignored. A file that isn't valid JSON, has the wrong types, a newer `format` or another plugin's ID is skipped, and nothing panics.
- Loading goes through the host, one gesture per parameter, so it's undoable and automatable. The `KEPT` parameters (mix and output) are saved in the file but left where they are on loading, the same rule as the factory presets.
- The menu shows the selected user preset's name while every parameter matches it, then the factory preset that matches, then "Custom". The selected user preset's name is a `#[persist = "user-preset"]` field, so it survives closing the editor and reloading the project. It's only written from the GUI thread and by state loading, never read by `process`.
- Save asks for a name and asks before replacing a file; it writes a temporary file and renames it, so a failed write never leaves half a preset. Delete asks first.
- All file access is on the GUI thread. The audio thread never touches it.

## Considered Options

- **The host's own preset system:** it differs per host and format and doesn't move between hosts (see [ADR 0013](0013-factory-presets-in-the-editor.md)).
- **Normalized values:** a range change would silently turn every saved preset into a different sound.
- **A shared crate:** the plugins are separate repositories; a copied file with its tests keeps each one building on its own.

## Consequences

- The `user-preset` persist key and the file format are saved identities: renaming them breaks saved sessions and presets.
- Changing `Plugin::NAME` moves the presets folder; don't, or move the files.
- A fix to `user_presets.rs` has to be copied to every plugin.
