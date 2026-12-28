# vq-fountain

Adapter of [VORQALUX](https://vorqalux.com) over the [`raptorq`](https://crates.io/crates/raptorq)
crate (RFC 6330), with the fixed parameters of its format. For a general RaptorQ library, use `raptorq`.

**Internal component** of `vorqalux-tx` (sending) and `vorqalux-rx` (receiving). Depend on those crates, not
on this one: it carries no stability promise of its own, and its API can change in any release. Status:
experimental, 0.x. API documentation is mostly in French.

- Source code: <https://github.com/freeKC/VORQALUX>
- Documentation: <https://github.com/freeKC/VORQALUX/blob/main/docs/sdk/en/index.md>

Licence: Apache-2.0. Copyright 2026 APROGSYS.
