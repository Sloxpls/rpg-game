# Working in rpg-game

Read README.md, docs/ARCHITECTURE.md, docs/MODULES.md and the relevant crate manifests before editing. Check git rev-parse --show-toplevel and git status before Git operations. Keep unrelated work intact.

## Shared repository workflow

The project is co-developed on `origin/master` (https://github.com/Sloxpls/rpg-game.git). Before making changes for every approved task or checkpoint batch, verify the working tree is clean and run `git pull --rebase`. If there are pre-existing local changes, conflicts, authentication problems or permission failures, preserve the work and resolve the blocker before starting implementation. Never automatically discard or stash another developer's changes.

After verification, review and stage only the intended changes, commit them, run `git pull --rebase` again and rerun affected checks if upstream changes were incorporated, then `git push`. Normal pushes to the shared branch are pre-approved for approved work; never force-push or rewrite published history. Report the pushed commit and any failures. A blocked push is not a successful sync. See docs/DEVELOPMENT.md for setup and commands.

Work in small steps scoped to the request. Confirm new gameplay requirements with the owner. Keep GAME_DESIGN.md undefined until approved. Avoid unused crates, speculative schemas and new dependencies without a concrete need. Never use unsafe Rust without explicit approval.

Use Cargo.lock and cargo tree to establish resolved versions. Consult matching crate documentation and examples before using an API. Do not guess signatures. Keep feature dependencies pointed toward game_core. Keep Avian inside game_physics and visual paths in game_rendering. Future input code should translate devices into actions. Future saves need versioned formats and stable IDs.

Add regression coverage for behavior changes. Prefer headless App tests for ECS behavior and test malformed content. Update related docs and record significant tradeoffs under docs/decisions. Run all four checks in docs/DEVELOPMENT.md and smoke-test visible changes. Report exact failures and skipped checks. Never claim verification without executing it.

## Checkpoint workflow

Use docs/ROADMAP.md as the single checklist. Work on one approved checkpoint or related batch at a time. Follow its “How we work” section for blockers, verification, commits, pushes and approval to continue. Keep setup and review tasks separate from checkpoint progress.

Read the matching tools/codex/skills/rpg-<topic>/SKILL.md for checkpoint, ecs, controls, physics, content, rendering or diagnostics work. On Windows check docs/DEVELOPMENT.md for the local Cargo cache. Nextest can speed up focused tests. Keep the full Cargo test run for verification.
