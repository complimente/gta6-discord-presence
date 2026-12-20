# GTA VI Discord Presence

A small read-only `.asi` plugin for GTA VI on the VODKA / VISE runtime. It publishes a Discord Rich Presence activity over Discord's local Windows IPC named pipe (`\\.\pipe\discord-ipc-0` … `discord-ipc-9`). The plugin does not make HTTP requests, open network sockets, patch game code, or write game memory.

## v0.1.0 scope

- Intended for GTA VI story mode and the supplied Xbox Series build `1.0.2.1` (`game_scarlett_master.exe` hosted through VODKA).
- Presence details: **GTA VI · Story Mode**.
- State: **Пешком** or **В транспорте**, read from the reference radio object's player-vehicle pointer.
- Discord elapsed-time timestamp for this plugin session.
- No song title, artist, station, coordinates, character name, vehicle model, or mission status is published.
- The zone option is reserved. There is no verified zone-name source in the supplied reference, so no zone is sent, even while `show_zone = true`.
- The reader checks the reference build's code signatures (the same 18-site / 75% test used by the supplied source) before reading the radio object. On another image it logs once and does not read game state.

**Important limitation:** the supplied code contains no confirmed story-mode/online classifier. This plugin makes no game changes and is intended only for offline story mode, but v0.1.0 cannot independently prove which mode is active. Do not load it in an online session. The `type` of the Discord activity remains Discord's normal **Playing** type; "В транспорте" is just the activity's state text.

## Example presence (text mock-up)

```text
GTA VI · Story Mode
В транспорте
Elapsed: 00:42:18
[large: GTA VI logo] [small: vehicle]
```

On foot, the state line changes to `Пешком` and the small vehicle image is omitted. The plugin does not include or upload a screenshot; the block above describes the expected Discord card.

## Install

1. Use the VODKA runtime with the ViceHook / VISE `.asi` loader.
2. Copy `gta6_discord_presence.asi` and `discord_presence.toml` next to each other into `vodka/mods/`.
3. Start Discord Desktop, then launch the game in offline story mode.
4. If Discord is not running, the plugin retries IPC connection at the configured interval. It logs a single offline/connected transition rather than spamming the log.

The plugin writes `gta6_discord_presence.log` beside its `.asi`. It does not install hooks or alter game state, and is designed to coexist with the Spotify Radio plugin.

## Discord Application ID and images

Discord RPC needs a Discord Application ID even when you want text-only presence. An empty `client_id` cannot publish Rich Presence; the plugin stays quiet and does not connect. This is a Discord protocol requirement, not a plugin setting.

1. Create an application in the Discord Developer Portal.
2. Copy its **Application ID** into `client_id` in `discord_presence.toml`.
3. To show images, add Rich Presence assets whose keys match `large_image_key` (`gta6_logo` by default) and `vehicle_image_key` (`vehicle` by default). Asset keys are case-sensitive. Leave either key empty to omit that image.
4. Restart the game after changing the config.

No song metadata is read from Spotify or Discord; this plugin only sends the game activity. If Discord already displays Spotify as a separate activity, that remains Discord's own integration.

## Configuration

`discord_presence.toml` is read from the `.asi` directory at startup. The update interval is clamped to a minimum of 10 seconds.

| Key | Default | Meaning |
|---|---:|---|
| `enabled` | `true` | Enable/disable this plugin. |
| `client_id` | `""` | Required Discord Application ID; blank means no Rich Presence. |
| `show_zone` | `true` | Reserved. No verified zone source is implemented yet. |
| `show_vehicle` | `true` | Show `Пешком` / `В транспорте`; vehicle image appears only in a vehicle. |
| `show_playtime` | `true` | Include elapsed session time. |
| `update_interval_seconds` | `10` | Refresh interval, minimum 10 seconds. |
| `details` | `GTA VI · Story Mode` | Main activity line. |
| `on_foot_text` | `Пешком` | State shown when no player vehicle is set. |
| `in_vehicle_text` | `В транспорте` | State shown when the player vehicle pointer is valid. |
| `large_image_key` | `gta6_logo` | Optional Discord application asset key. |
| `vehicle_image_key` | `vehicle` | Optional Discord application asset key. |

## Build

Requirements: Windows x64, Rust toolchain `1.100.1` (pinned in `rust-toolchain.toml`), and Cargo. From the repository root, run one command in PowerShell:

```powershell
.\tools\build.ps1
```

The script runs `cargo build --release --locked`, then copies the built DLL to the ASI extension. Outputs:

```text
target/release/gta6_discord_presence.dll
target/release/gta6_discord_presence.asi
gta6_discord_presence.asi   # repository-root copy
```

The `.asi` is the same Windows DLL with an `.asi` filename. The root copy is ready to commit if you want the binary tracked alongside the source. The GitHub Release workflow packages the `.asi` and `.dll` as release assets.

## Русский

Мод показывает в Discord только **GTA VI · Story Mode**, состояние **«Пешком» / «В транспорте»** и время сессии. Музыку, точные координаты, имя персонажа, модель машины и миссию не публикует. Район пока не показывается: подтверждённого чтения названий зон в референсе нет. Для Rich Presence обязателен Discord Application ID — пустой `client_id` означает, что RPC не запускается. Устанавливать только для офлайн Story Mode; текущая версия не умеет сама отличать Story Mode от Online.

## Known limitations

- Jason/Lucia identification is not implemented: no verified player identity reader and mapping were found in the checked reference. No character name is guessed.
- The imported v0.1.0 IPC implementation has a framing and handshake defect, so Discord presence should not be expected to connect until it is fixed. See `docs/implementation-notes.md`.
- The plugin cannot detect Online mode. Do not load it in Online; use only offline Story Mode.

The game-layout reference is [GTA-VI-Spotify-Radio by c4k3ss](https://github.com/c4k3ss/GTA-VI-Spotify-Radio), licensed under MIT; its license is preserved in `licenses/GTA-VI-Spotify-Radio-MIT.txt`.
