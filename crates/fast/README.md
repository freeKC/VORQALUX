# vq-fast

Reception of FF1, the fast profile of [VORQALUX](https://vorqalux.com), which transfers files by light from
a screen to a camera: finds the signal in camera images, calibrates, decodes the LDPC blocks and assembles
the states.

**Internal component** of `vorqalux-rx` (receiving). Depend on that crate, not on this one: it carries no stability
promise of its own, and its API can change in any release. Status: experimental, 0.x. API documentation is
mostly in French.

- Source code: <https://github.com/freeKC/VORQALUX>
- Documentation: <https://github.com/freeKC/VORQALUX/blob/main/docs/sdk/en/index.md>

Licence: Apache-2.0. Copyright 2026 APROGSYS.
