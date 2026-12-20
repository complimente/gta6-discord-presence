# v0.1.0 implementation notes

## Game reader

`build.rs` reuses the read-only 18-site code-signature check described in the supplied `asi/src/lib.rs`. It accepts the image when at least 75% of sites match. It applies no patch and does not search for arbitrary signatures at runtime.

`game.rs` uses only the known radio-object global/vtable and the documented `O_PLAYER_VEH` field at object offset `0xF90`. It validates readable committed memory before dereferencing. This supports a binary in-vehicle/on-foot state only; it does not resolve model hash, name, class, character, coordinates, mission, or zone labels.

The `world_radios` logic in the reference watches wave-player activity and station playback; it does not require or expose the player's coordinates. `pad.rs`/`hidpad.rs` read controller input. `natlog.rs` and `probe.rs` are targeted research tools for script text keys and asset-registry entries, not generic player-state readers.

## Discord transport

The plugin enumerates `\\.\pipe\discord-ipc-0` through `discord-ipc-9`, performs the Discord RPC handshake, and sends `SET_ACTIVITY`. It does not use HTTP, sockets, or Spotify metadata. IPC retries use the configured interval (never below 10 seconds) and missing Discord is logged only on state transition.

Discord RPC requires an Application ID even for a text-only activity. Empty `client_id` therefore intentionally disables IPC.

## Follow-up research before richer activity

To add character/vehicle names/zone without guessing, obtain verified build `1.0.2.1` readers and mappings for:

- player ped / character identity;
- entity position and a zone lookup or localized zone-name resolver;
- vehicle model hash, localized display name, and icon class;
- an offline story-mode classifier if strict mode gating is required.

## Character research (stage 1)

The MIT-licensed [GTA-VI-Spotify-Radio by c4k3ss](https://github.com/c4k3ss/GTA-VI-Spotify-Radio), revision `fa276d34a9e58bf2d309aa47775b8d977c79db25`, was checked for a verified way to identify the active player as Jason or Lucia. Its references to the characters do not establish a player identity reader or identity mapping. TODO: obtain a verified reader and mapping for build 1.0.2.1 before displaying a character name. The reference's MIT license is retained in `licenses/GTA-VI-Spotify-Radio-MIT.txt`.

## IPC correction and verification status

The imported IPC frame code writes and reads the length before the opcode, and the handshake checks for opcode 2. Discord's RPC framing uses opcode before length, while READY is a FRAME (opcode 1); opcode 2 is CLOSE. The frame order and handshake opcode have been corrected, and a frame serialization test was added. The correction has not yet been built or tested with Discord on Windows.
