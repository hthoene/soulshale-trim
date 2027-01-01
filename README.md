<p align="center">
  <img src="https://raw.githubusercontent.com/hthoene/soulshale/dev/docs/assets/logo.svg" width="96" alt="Soulshale logo">
</p>

<h1 align="center">Soulshale Trim</h1>

<p align="center">
  <b>Smaller worlds for servers where players explore a lot.</b><br>
  A Soulshale plugin that removes chunks nobody really used. You can bring them back for 14 days.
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
  <a href="#install">Install</a> ·
  <a href="#trim-a-world">Trim a world</a> ·
  <a href="#commands">Commands</a> ·
  <a href="#settings">Settings</a> ·
  <a href="https://github.com/hthoene/soulshale-trim/releases">Downloads</a>
</p>

Players who fly or ride far leave behind many chunks they only passed by. Trim removes them to save disk
space. When someone comes back, the chunk is made again from the world seed.

It keeps every chunk where players spent more than 10 seconds or left traces such as filled chests,
signs, named animals or dropped items. Land around the spawn, beds, portals and lodestones stays too.

## Install

Players need nothing.

1. Download the `.soul` file from the [releases](https://github.com/hthoene/soulshale-trim/releases). **Take the
   release with the same version as your server**; `/soulshale version` shows it. One file works on Linux,
   Windows and macOS (64-bit).
2. Put it into the `plugins/` folder of your server and restart the server.

**It works when** `/trim` answers with its status. Only operators (level 4) and the console can use it.

## Trim a world

> **Trimming deletes chunks.** Read these three points first:
>
> - **Make a backup:** `/soulshale backup before-trim`. Trim makes one by itself only if you have turned on
>   automatic backups (`backup.interval`).
> - **Undo has limits.** `/trim undo` cannot bring back a chunk that was generated again in the meantime.
>   Removed chunks are kept for 14 days, then they are deleted.
> - **Freshly pregenerated land counts as unused.** Trim removes it again.

1. **Look.** This changes nothing. It shows how many chunks would go, how much space that frees, and
   where. Click a region to teleport there. If it shows **unreadable player files**, the homes of these
   players are not protected: repair or restore the files named in the server log first.

   ```text
   /trim start minecraft:overworld
   ```

2. **Confirm** within 30 minutes. The trim runs in the background, and a restart does not stop it.

   ```text
   /trim confirm
   ```

3. **Check your world.** If something is missing, undo it right away:

   ```text
   /trim undo
   ```

The removed chunks still take up space until the 14 days are over. `/trim purge` deletes them now.
**After that there is no undo.**

## Commands

`<world>` is a dimension such as `minecraft:overworld`. Without it, your own world is meant.

| Command | What |
|---|---|
| `/trim`, `/trim status` | Running and planned trims, with clicks that fill in what can be done, and the trims that can be undone. |
| `/trim start [<world>] [inhabited <seconds>]` | Scans the world and shows what would be removed; another time limit with `inhabited`. |
| `/trim confirm [<world>]` | Starts the planned trim (within 30 minutes of `start`). |
| `/trim pause`, `continue`, `cancel [<world>]` | Pauses, continues (also `resume`) or cancels running trims; removed chunks stay in the undo store. |
| `/trim undo [<world>]` | Puts the chunks of the newest trim back where nothing was generated meanwhile. |
| `/trim purge [<world>]` | Deletes the undo stores (of all worlds without `<world>`). |

## Settings

The first start writes `plugins/soulshale-trim/config.toml`, where every setting is explained. Change what you
need and restart the server. An environment variable `SOULSHALE_TRIM__<KEY>` (for example `SOULSHALE_TRIM__KEEP_DAYS`) wins over the file.

<details>
<summary>All settings</summary>

| Key | Default | What |
|---|---|---|
| `max-inhabited-seconds` | `10` | Chunks players spent more seconds near are kept (0 to 3600). |
| `protect-radius` | `4` | Chunks kept around respawn points, last and death positions, portals and lodestones (0 to 32). |
| `spawn-radius` | `16` | Chunks kept around the world spawn, in the End around 0 0 (0 to 64). |
| `keep-days` | `14` | Days a trim stays in the undo store; `0` = until `/trim purge` (0 to 3650). |
| `backup-first` | `true` | A named backup `pre-trim` before a world's first trim when backups are set up. |
| `chat.name` | `Trim` | Name in front of the plugin's messages; empty = none. |
| `chat.accent`, `chat.marks`, `chat.text`, `chat.values`, `chat.errors` | `#e6b04a`, `dark_gray`, `gray`, `white`, `red` | Colours of the messages: a name of the game or `#rrggbb`. |

</details>

**In the browser:** with a panel such as [SoulPanel](https://github.com/hthoene/SoulPanel) you change the
settings on a page, with the explanation of each one beside it. They are written to `config.toml` and count
after a restart. Without a panel nothing changes.

## AI agents

An AI agent can help you trim. You need a plugin that connects AI agents to your server; it finds these
functions by itself:

| Function | What | Kind |
|---|---|---|
| `get_status` | Running work, plans and the undo store | reads, locked |
| `get_settings` | The settings | reads |
| `scan_world` | Shows what a trim would remove | changes |
| `confirm_trim` | Removes the chunks of the plan | dangerous |
| `pause_trim`, `cancel_trim` | Pauses or stops a running trim | changes |
| `continue_trim` | Continues a paused trim | dangerous |
| `undo_trim` | Puts the chunks of the newest trim back | dangerous |
| `purge_undo` | Deletes the undo stores of a world for good | dangerous |

The dangerous ones can show beforehand what they would do. They do the same as the commands, with
the same limits. All except `get_settings` are locked for WebAssembly plugins until you allow them:
`/wasm grant <plugin> plugins.call.soulshale-trim:tools`.
Native and Paper plugins can always call them.

## More

- [How trimming works, and what counts as a trace of players](https://docs.soulshale.org/commands/world-tools)
- [Technical reference](https://github.com/hthoene/soulshale/blob/main/docs/worlds.md#trimming-barely-visited-chunks)
- Questions: [Discord](https://discord.soulshale.org)
- Problems: [issues](https://github.com/hthoene/soulshale-trim/issues)

<details>
<summary>Check a download</summary>

Each release has the checksums `SHA256SUMS`, a Sigstore signature of them and a build provenance attestation:

```sh
sha256sum -c SHA256SUMS
cosign verify-blob --bundle SHA256SUMS.sigstore.json \
  --certificate-identity https://github.com/hthoene/soulshale-trim/.github/workflows/release.yml@refs/heads/main \
  --certificate-oidc-issuer https://token.actions.githubusercontent.com SHA256SUMS
gh attestation verify soulshale-*-trim.soul --repo hthoene/soulshale-trim
```

</details>

<details>
<summary>Build it yourself</summary>

```sh
cargo build --locked --release
```

The toolchain is pinned in `rust-toolchain.toml`; the plugin SDK `soulshale-plugin` is pinned to
a commit of [Soulshale](https://github.com/hthoene/soulshale) in `Cargo.toml`. Put `plugin.toml`
and the library from `target/release/` (`libsoulshale_trim.so`, `soulshale_trim.dll` or
`libsoulshale_trim.dylib`) into `plugins/soulshale-trim/` of the server folder.

</details>

## License

Licensed under the [Apache License, Version 2.0](LICENSE); see [NOTICE](NOTICE).

Soulshale is not an official Minecraft product and is not approved by or associated with Mojang
or Microsoft.
