# অরুণ : ARUN — Next-Generation Bangla Keyboard

**Bangla Typing, Reimagined.**

ARUN is a modern, lightweight, privacy-first Bangla Keyboard and Input Suite for Windows 10 and Windows 11, built with Rust, Tauri 2, React, TypeScript, and Windows native APIs.

## Workspace Structure

- `crates/arun-core` — Bangla Unicode utilities, text diffing, shared configuration, logging, errors, and Unicode ↔ Bijoy foundation.
- `crates/arun-phonetic` — Avro-compatible phonetic transliteration, autocorrect, and composition state.
- `crates/arun-layouts` — Fixed keyboard layouts (`.avrolayout` XML parser, Modern & Old-style layout engines).
- `crates/arun-predict` — Dictionary lookup, spell checker, and privacy-first N-gram + SQLite next-word prediction.
- `crates/arun-hook` — Non-blocking Windows keyboard/mouse hook, caret tracking, and batched Unicode `SendInput`.
- `crates/arun-voice` — Native audio capture, VAD, and pluggable Bangla/English speech recognition.
- `apps/arun-desktop` — Tauri 2 desktop shell + React/TypeScript/Tailwind UI + 13-theme engine.
- `tests/`, `benchmarks/`, `security/` — Workspace integration tests, performance benchmarks, and security audits.

## Development Commands

```powershell
cargo check --workspace
cargo test --workspace
```
