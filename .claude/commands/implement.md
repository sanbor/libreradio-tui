---
description: Implement a feature from spec with tests and coverage verification
argument-hint: <feature-or-area>
---

You are implementing a feature for the LibreRadio TUI app (Rust). The user has requested: **$ARGUMENTS**

Follow these 14 steps in order. Do not skip steps. Track which steps you complete, skip, or partially complete — you will report on this in Step 14.

---

## Step 1: Understand

Read the project spec and plan to understand requirements and architecture:

1. Read `SPEC.md` — this is the **behavioral truth**. Every key binding, screen layout, API call, and edge case defined here must be matched exactly.
2. Read `PLAN.md` — this is the **architectural guide**. It defines the file structure, crate choices, and phased delivery.
3. Scan existing source files in `src/` and `tests/` to understand what is already built and what conventions are in use.
4. Create a task to track your progress through these steps.

Identify which parts of SPEC.md and PLAN.md relate to **$ARGUMENTS**.

---

## Step 2: Plan

Determine exactly what needs to be built:

1. List every file to create or modify, organized by layer:
   - **Models** (`src/models/`) — `serde` structs with computed helper methods
   - **Services** (`src/services/`) — types with `Arc<Mutex<T>>` for shared state; `AudioService` uses a dedicated thread
   - **UI screens** (`src/ui/screens/`) — ratatui `Widget` impls or render functions
   - **UI components** (`src/ui/components/`) — reusable widgets
   - **App state** (`src/app.rs`) — event dispatch and state transitions
   - **Tests** (`tests/` and `#[cfg(test)]` modules) — unit + integration
2. Identify dependencies on features not yet built. If small, build them. If large, note them.
3. Update your task with the plan.

---

## Step 3: Implement

Write the code following these project conventions:

- **Language:** Rust (edition 2021, MSRV 1.75)
- **TUI:** ratatui + crossterm. Render functions accept `&mut Frame` and a `Rect` area.
- **Async:** tokio for network; `std::sync::mpsc` channels for audio thread control.
- **Services:** `Arc<Mutex<T>>` for shared state; async services use `tokio::sync::Mutex` when needed.
- **Audio:** rodio in a dedicated `std::thread`. Never use `reqwest::blocking` inside a tokio thread.
- **Error handling:** `anyhow::Result` at app level; `thiserror`-derived `AppError` for typed service errors.
- **Persistence:** atomic JSON writes (temp file + `fs::rename`). Use the `dirs` crate for platform-correct data paths.
- **Logging:** `tracing` to file, never to stderr (would corrupt the TUI).
- **No third-party dependencies beyond those in `Cargo.toml`** without checking with the user first.

---

## Step 4: Write Tests

Write thorough tests following established patterns:

- Unit tests in `#[cfg(test)]` modules within each source file
- Integration tests in `tests/` using JSON fixtures (real API response snapshots)
- For service tests requiring HTTP: use `mockito` or a test server — never hit the real API in tests
- Test all logic branches: success paths, error paths, edge cases, empty states
- For audio tests: test the `IcyReader` byte-stripping and metadata parsing without real audio hardware

**Never write tests that depend on real network access.**

---

## Step 5: Build & Test

```bash
# Build (all warnings are errors in CI — fix them all)
cargo build 2>&1

# Test
cargo test 2>&1

# Check for warnings
cargo clippy 2>&1
```

---

## Step 6: Fix & Iterate

If there are build errors, test failures, or clippy warnings:

1. Read the error output carefully
2. Fix the issues
3. Go back to Step 5

**Keep looping Steps 5–6 until:**
- Zero build errors and zero clippy warnings
- All tests pass

---

## Step 7: Final Verification

Before declaring done:

1. **Re-read the relevant sections of SPEC.md** — verify every behavioral detail (key bindings, states, error messages, layout) is correctly implemented.
2. **Re-read the relevant sections of PLAN.md** — verify the implementation follows the prescribed architecture (correct layers, correct crates, correct patterns).
3. **Run the full test suite one final time** to confirm everything passes.
4. **Summarize** what was built: files created/modified, features implemented, tests written, any known limitations.

---

## Step 8: Self Code Review

Re-read every file you created or modified. Review with a critical eye as if reviewing someone else's PR:

1. **Bugs** — Logic errors, off-by-one, incorrect state transitions, race conditions (Arc<Mutex> deadlocks, channel send after receiver dropped), unhandled edge cases.
2. **Spec compliance** — Compare each behavior against SPEC.md line by line. Are all key bindings handled? Are all states shown? Are error messages correct?
3. **Conventions** — Does the code follow project patterns? Correct layer, naming, no blocking calls in async context, no stderr output?
4. **Design** — Unnecessary complexity, dead code, unused parameters, duplicated logic.

**Fix every bug you find.** For design observations that don't warrant a fix, note them briefly. After fixing, re-run the full test suite.

---

## Step 9: Update Docs

Update `SPEC.md` and `PLAN.md` with any decisions and edge cases discovered during implementation:

1. **SPEC.md** — Add or refine behavioral details, edge cases, error scenarios, or key binding interactions discovered during implementation.
2. **PLAN.md** — Document architectural decisions: crate quirks encountered, patterns chosen, deviations from the original plan with rationale, and gotchas future implementers should know.
3. **PLAN.md — Implementation Notes** — At the end of the relevant phase section, add an `**Implementation notes (Phase N):**` block capturing:
   - **Mistakes made and how they were fixed**
   - **Non-obvious patterns that worked**
   - **Corrections to the plan**
   - **Time sinks to avoid**

---

## Step 10: Code Review

Review the full changeset as a cohesive unit:

1. **Correctness** — Does the change do what was requested? Gaps between files?
2. **Consistency** — Naming, error handling, and architectural boundaries consistent across files?
3. **Completeness** — Any TODOs, placeholder values, or test stubs that don't assert anything?
4. **Regression risk** — Could any change break existing functionality?
5. **Test quality** — Do tests validate behavior, not just exercise code paths?

**Fix every issue you find.** Re-run tests.

---

## Step 11: Update Changelog

Append a new entry to `CHANGELOG.md`. Create it if it doesn't exist.

```markdown
## YYYY-MM-DD — Brief title of the change

**Prompt:** `/implement $ARGUMENTS`

**Changes:**
- Bullet list summarizing what was built, modified, or fixed
- Include files created, features added, and notable decisions
```

---

## Step 12: Final Consistency Check

Re-read `SPEC.md`, `PLAN.md`, and `CHANGELOG.md` in full. Verify they are mutually consistent and accurately reflect the current implementation.

---

## Step 13: Update .gitmessage

Append to `.gitmessage` in the project root (create if absent):

```
# --- /implement $ARGUMENTS (YYYY-MM-DD) ---
<subject line: concise summary, under 70 characters>

- Bullet list of key changes
- Notable decisions or deviations
```

Show the full `.gitmessage` contents to the user and remind them:
*"When you're ready to commit, run `git commit -F .gitmessage`. **Do not commit automatically** — always ask first."*

---

## Step 14: Step Status Report

Display a summary table for every step:

| Step | Name | Status | Notes |
|------|------|--------|-------|
| 1 | Understand | Done / Skipped / Partial | |
| … | … | … | |

After the table:
- **Recommendations** — Any steps that should be re-run
- **Ready to commit?** — Yes/No with explanation
- **What could be improved** — 3–5 specific, actionable improvements
- **Best next steps** — 3–5 concrete `/implement` suggestions ordered by impact
