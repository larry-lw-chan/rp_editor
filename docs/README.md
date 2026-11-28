# Documentation index

Start with **[PROJECT_STATE.md](PROJECT_STATE.md)** — it is the resume file: what exists, what is verified, how to run it, and what to do next.

| Document | Use it for |
| --- | --- |
| [PROJECT_STATE.md](PROJECT_STATE.md) | Current status, quick start, repository map, known limitations, resume checklist |
| [UI_GUIDE.md](UI_GUIDE.md) | What the editor looks like and how to operate it (toolbar, presets, signal chain, block editor) |
| [ROADMAP.md](ROADMAP.md) | Remaining work with acceptance criteria (hardware verification first) |
| [DECISIONS.md](DECISIONS.md) | Architecture and product decisions, with rationale and trade-offs |
| [TESTING.md](TESTING.md) | Test commands, what is covered, hardware checklist, fixture capture, CI notes |
| [SESSION_LOG.md](SESSION_LOG.md) | Chronological record of the implementation and UI iterations |
| [PORTING.md](PORTING.md) | Crate map, data pipeline, protocol/device notes, how to add a device |

## Crate architecture

Each crate has its own detailed architecture note:

- [rp-edit-proto](../crates/rp-edit-proto/Architecture.md) — SysEx framing, packing, typed messages, generated IDs
- [rp-edit-model](../crates/rp-edit-model/Architecture.md) — device/effect/parameter model, TOML data, preset XML
- [rp-edit-midi](../crates/rp-edit-midi/Architecture.md) — transports, request/reply service, preset transfer, events
- [rp-edit-app](../crates/rp-edit-app/Architecture.md) — egui editor, state/controllers/views, signal chain, block editor
- [rp-edit-cli](../crates/rp-edit-cli/Architecture.md) — headless diagnostics and preset tools

The original C editor is archived in [../reference/README.md](../reference/README.md).

Last updated: 2026-11-27
