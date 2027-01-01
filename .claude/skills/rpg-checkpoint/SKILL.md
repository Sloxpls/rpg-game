---
name: rpg-checkpoint
description: Select and verify one approved roadmap batch for the sandbox or shared engine.
---

Read docs/ROADMAP.md. Take the first open step under Now and use the milestone table for priority. Look up numbered IDs in docs/ROADMAP-BACKLOG.md and finished work in docs/ROADMAP-HISTORY.md. Revisit blockers when their prerequisites pass. ENGINE_MIGRATION_PLAN.md is guidance. A review does not authorize implementation.

Before a batch, propose its scope and pass conditions and follow the approval and Git workflow. Record new issues with stable IDs, reproduction steps and a verification goal. Keep failed or untested work open. For a structural move compare package edges, source identity, fixture paths and both desktop and headless behavior as described in docs/DEVELOPMENT.md.

After verification move the finished step to the history with a short note and update the milestone table. Review the staged diff, commit, pull with rebase, recheck affected changes and push normally. Report the commit, sync status and skipped checks. Wait for approval before continuing.
