# Changelog

The changes of each version for server owners.

## Unreleased

- **`/trim start` tells when homes are not protected.** When the server cannot read a player's file, it does
  not know where that player lives. The result now shows how many such files there are, before you
  confirm. A trim also stops by itself when more files have become unreadable since. This needs the
  Soulshale version after 0.1.0-beta.44.
- **You can change the settings in the browser,** with a panel such as
  [SoulPanel](https://github.com/hthoene/SoulPanel). Changed settings count after a restart.
  More in [Settings](README.md#settings).

## 1.1.0

- **Plugins that connect AI agents can help you trim.** They can scan a world, show what a trim would
  remove, trim, pause, stop and undo, with the same limits as `/trim`. What removes or changes chunks
  counts as dangerous and can be shown beforehand. More in [AI agents](README.md#ai-agents).
