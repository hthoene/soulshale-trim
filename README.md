<p align="center">
  <img src="https://raw.githubusercontent.com/hthoene/soulshale/dev/docs/assets/logo.svg" width="96" alt="Soulshale logo">
</p>

<h1 align="center">Soulshale Trim</h1>

<p align="center">
  <b>Smaller worlds, nothing lost.</b><br>
  A native Soulshale plugin that removes chunks players only passed by, with an undo store.
</p>

<p align="center">
  <a href="https://github.com/hthoene/soulshale-trim/actions/workflows/check.yml?query=branch%3Amain"><img src="https://img.shields.io/github/actions/workflow/status/hthoene/soulshale-trim/check.yml?branch=main&label=check&logo=github" alt="Check status on main"></a>
  <a href="https://github.com/hthoene/soulshale-trim/releases"><img src="https://img.shields.io/github/v/release/hthoene/soulshale-trim?include_prereleases&sort=semver&label=release" alt="Latest release"></a>
  <img src="https://img.shields.io/badge/plugin%20API-1.0-dea584" alt="Plugin API 1.0">
  <a href="LICENSE"><img src="https://img.shields.io/github/license/hthoene/soulshale-trim?color=blue" alt="License: Apache 2.0"></a>
</p>

<p align="center">
  <a href="https://github.com/hthoene/soulshale"><img src="https://img.shields.io/badge/server-Soulshale-e2ac3f" alt="Soulshale"></a>
  <a href="https://docs.soulshale.org"><img src="https://img.shields.io/badge/docs-docs.soulshale.org-e2ac3f" alt="Documentation"></a>
  <a href="https://discord.soulshale.org"><img src="https://img.shields.io/badge/Discord-join-5865f2?logo=discord&logoColor=white" alt="Discord"></a>
</p>

<p align="center">
  <a href="#features">Features</a> ·
  <a href="#installation">Installation</a> ·
  <a href="#commands">Commands</a> ·
  <a href="#configuration">Configuration</a> ·
  <a href="#building-from-source">Building</a> ·
  <a href="https://github.com/hthoene/soulshale-trim/releases">Downloads</a>
</p>

For server owners whose worlds grow from exploring. Players who fly or ride far leave behind many
chunks they only passed by. Trim removes them to save disk space; when someone comes back, they
are generated again from the world seed, the same as before.

## Features

- **Only chunks without traces of players.** A chunk is removed only when players spent at most
  `max-inhabited-seconds` near it (Vanilla's `InhabitedTime`) and its stored data shows nothing
  of players: no block entities they made or used, no entities of theirs, no named or tamed mobs,
  no data of plugins or mods.
- **Protected places.** Chunks around respawn points, last and death positions, lit nether
  portals, lodestones and the world spawn stay, and so do loaded chunks and chunks near players.
- **Look first.** `/trim start` only shows what would be removed, the disk space freed and the
  regions with the most chunks (a click teleports there); nothing changes before `/trim confirm`.
- **Undo.** Every removed chunk goes into an undo store first (`trim/` in the server folder);
  `/trim undo` puts the newest trim back. Before a world's first trim a named backup `pre-trim`
  is made when backups are set up.
- **Safe and gentle.** It never touches a world file itself: the server judges, stores and removes
  the chunks, region by region in the background, waits while ticks get slow, and survives
  restarts. A crash leaves the old or the new region file.
- **Sleep-safe:** a running trim holds the server awake; otherwise the server may sleep with it
  loaded.

Full description: [trimming in the worlds guide](https://github.com/hthoene/soulshale/blob/dev/docs/worlds.md#trimming-barely-visited-chunks).

## Installation

1. Download `soulshale-<version>-mc<minecraft>-trim.soul` from the
   [releases](https://github.com/hthoene/soulshale-trim/releases) whose version matches your
   Soulshale server (tag `v<version>+mc<minecraft>`). One package holds the plugin for Linux
   (x86_64, arm64), Windows (x86_64) and macOS (arm64, x86_64).
   Releases start with Beta.35; through Beta.34 the package is in the
   [server release](https://github.com/hthoene/soulshale/releases).
2. Put it into the server's `plugins/` folder and restart the server.

Plugins need `plugins.enabled` (on by default). On Linux the server starts `soulshale-gnu` for
them, which the server's release archive holds.

### Verify a download

Each release has `SHA256SUMS`, a keyless Sigstore signature of it and a build provenance
attestation:

```sh
sha256sum -c SHA256SUMS
cosign verify-blob --bundle SHA256SUMS.sigstore.json \
  --certificate-identity https://github.com/hthoene/soulshale-trim/.github/workflows/release.yml@refs/heads/main \
  --certificate-oidc-issuer https://token.actions.githubusercontent.com SHA256SUMS
gh attestation verify soulshale-*-trim.soul --repo hthoene/soulshale-trim
```

## Commands

Operators (level 4) and the console. `<world>` is a dimension such as `minecraft:overworld`;
without it a player's own world is meant.

| Command | What |
|---|---|
| `/trim`, `/trim status` | Running and planned trims, with buttons, and the trims that can be undone. |
| `/trim start [<world>] [inhabited <seconds>]` | Scans the world and shows what would be removed; another time limit with `inhabited`. |
| `/trim confirm [<world>]` | Starts the planned trim (within 30 minutes of `start`). |
| `/trim pause`, `continue`, `cancel [<world>]` | Pauses, continues (also `resume`) or cancels running trims; removed chunks stay in the undo store. |
| `/trim undo [<world>]` | Puts the chunks of the newest trim back where nothing was generated meanwhile. |
| `/trim purge [<world>]` | Deletes the undo stores (of all worlds without `<world>`). |

```text
/trim start minecraft:overworld
/trim confirm
/trim status
/trim undo
```

## Configuration

`plugins/soulshale-trim/config.toml` is written with every key and its explanation on the first
start. An environment variable `SOULSHALE_TRIM__<KEY>` (e.g. `SOULSHALE_TRIM__KEEP_DAYS`) wins
over the file.

| Key | Default | What |
|---|---|---|
| `max-inhabited-seconds` | `10` | Chunks players spent more seconds near are kept (0 to 3600). |
| `protect-radius` | `4` | Chunks kept around respawn points, last and death positions, portals and lodestones (0 to 32). |
| `spawn-radius` | `16` | Chunks kept around the world spawn, in the End around 0 0 (0 to 64). |
| `keep-days` | `14` | Days a trim stays in the undo store; `0` = until `/trim purge` (0 to 3650). |
| `backup-first` | `true` | A named backup `pre-trim` before a world's first trim when backups are set up. |

## Building from source

```sh
cargo build --locked --release
```

The toolchain is pinned in `rust-toolchain.toml`; the plugin SDK `soulshale-plugin` is pinned to
a commit of [Soulshale](https://github.com/hthoene/soulshale) in `Cargo.toml`. Put `plugin.toml`
and the library from `target/release/` (`libsoulshale_trim.so`, `soulshale_trim.dll` or
`libsoulshale_trim.dylib`) into `plugins/soulshale-trim/` of the server folder.

## License

Licensed under the [Apache License, Version 2.0](LICENSE); see [NOTICE](NOTICE).

Soulshale is not an official Minecraft product and is not approved by or associated with Mojang
or Microsoft.
