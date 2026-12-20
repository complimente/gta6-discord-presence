```text
gta6-discord-presence/
├── .github/
│   └── workflows/
│       └── release.yml
├── src/
│   ├── build.rs
│   ├── config.rs
│   ├── discord.rs
│   ├── game.rs
│   └── lib.rs
├── tools/
│   └── build.ps1
├── docs/
│   └── implementation-notes.md
├── .gitattributes
├── .gitignore
├── CHANGELOG.md
├── Cargo.lock
├── Cargo.toml
├── LICENSE
├── README.md
├── discord_presence.toml
└── rust-toolchain.toml
```

The one-command Windows build additionally creates `target/release/gta6_discord_presence.asi` and a repository-root `gta6_discord_presence.asi` copy. Those generated binaries are not included in the source archive.
