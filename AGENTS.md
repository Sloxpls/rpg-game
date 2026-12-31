# Working in rpg-game

Read README.md, docs/ARCHITECTURE.md, docs/MODULES.md and the relevant crate manifests before editing. Check git rev-parse --show-toplevel and git status before Git operations. Keep unrelated work intact. Never push without explicit approval.

Work in small steps scoped to the request. Confirm new gameplay requirements with the owner. Keep GAME_DESIGN.md undefined until approved. Avoid unused crates, speculative schemas and new dependencies without a concrete need. Never use unsafe Rust without explicit approval.

Use Cargo.lock and cargo tree to establish resolved versions. Consult matching crate documentation and examples before using an API. Do not guess signatures. Keep feature dependencies pointed toward game_core. Keep Avian inside game_physics and visual paths in game_rendering. Future input code should translate devices into actions. Future saves need versioned formats and stable IDs.

Add regression coverage for behavior changes. Prefer headless App tests for ECS behavior and test malformed content. Update related docs and record significant tradeoffs under docs/decisions. Run all four checks in docs/DEVELOPMENT.md and smoke-test visible changes. Report exact failures and skipped checks. Never claim verification without executing it.
