# Fortress build notes

- The simulation, map generation, economy and save format are in `core/` (`world.rs`, `tile.rs`; host-tested: `cd core && cargo test`, about a minute in debug because of the long-run tests). Keep all arithmetic saturating (`gain`/`spend`, `RES_CAP`); `core/tests/sim.rs` runs 100k-tick games against the invariants.
- Randomness: a xorshift generator inside `World`, seeded from the TRNG by the shell and stored in the save (so tests and restores are deterministic).
- Shell: `src/main.rs` routes GAM messages and runs the appkit pump (one tick per 2 s) only while the app is in front; `src/app.rs` maps keys to core calls, saves and draws.
- Storage: dict `fortress`, key `fortress`, one versioned JSON blob; saved when dirty on leave, background, every 600 ticks and when the fortress falls. Unreadable or newer data is never overwritten.
- Backspace/F4 leave from the map and go back elsewhere. `∴` is never delivered. Leave with `kit::leave`, never `terminate_process`.
