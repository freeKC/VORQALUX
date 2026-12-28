# vq-p0

Format and emission of P0, the older profile of [VORQALUX](https://vorqalux.com), which transfers files by
light from a screen to a camera. No I/O: geometry, ArUco markers, Haar layer, modulator, sRGB.

**Internal component** of `vorqalux-tx` (sending) and `vorqalux-rx` (receiving). Depend on those crates, not
on this one: it carries no stability promise of its own, and its API can change in any release. Status:
experimental, 0.x. API documentation is mostly in French.

- Source code: <https://github.com/freeKC/VORQALUX>
- Documentation: <https://github.com/freeKC/VORQALUX/blob/main/docs/sdk/en/index.md>

Licence: Apache-2.0. Copyright 2026 APROGSYS.
