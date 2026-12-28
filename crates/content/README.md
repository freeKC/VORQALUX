# vq-content

File preparation and verification for [VORQALUX](https://vorqalux.com), which transfers files by light
from a screen to a camera: SHA-256, Merkle tree and proofs, chunk catalogue, cleaning of received file
names.

**Internal component** of `vorqalux-tx` (sending) and `vorqalux-rx` (receiving). Depend on those crates, not
on this one: it carries no stability promise of its own, and its API can change in any release. Status:
experimental, 0.x. API documentation is mostly in French.

- Source code: <https://github.com/freeKC/VORQALUX>
- Documentation: <https://github.com/freeKC/VORQALUX/blob/main/docs/sdk/en/index.md>

Licence: Apache-2.0. Copyright 2026 APROGSYS.
