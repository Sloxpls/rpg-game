#!/usr/bin/env bash
# Update the current branch when a Claude Code session starts (.claude/settings.json).
# Prints one line for the session. Never stashes or discards work, and never blocks the session.
cd "$(dirname "$0")/.." || exit 0
export GIT_TERMINAL_PROMPT=0 GCM_INTERACTIVE=never

if ! upstream=$(git rev-parse --abbrev-ref '@{upstream}' 2>/dev/null); then
    echo "Session sync skipped: no upstream branch (detached HEAD, rebase in progress or unpublished branch)."
    exit 0
fi
if [ -n "$(git status --porcelain --untracked-files=no)" ]; then
    echo "Session sync skipped: uncommitted changes. Resolve them, then run git pull --rebase before starting a task."
    exit 0
fi

before=$(git rev-parse HEAD)
if output=$(git pull --rebase 2>&1); then
    if [ "$before" = "$(git rev-parse HEAD)" ]; then
        echo "Session sync: already up to date with $upstream."
    else
        echo "Session sync: updated from $upstream, now at $(git log -1 --format='%h %s')."
    fi
    exit 0
fi

# The branch was attached above, so any rebase in progress here is the one this script started.
if [ -d "$(git rev-parse --git-path rebase-merge)" ] || [ -d "$(git rev-parse --git-path rebase-apply)" ]; then
    git rebase --abort >/dev/null 2>&1
    echo "Session sync FAILED: local commits conflict with $upstream. The rebase was aborted. Resolve this before editing."
else
    echo "Session sync FAILED, the branch may be out of date. Resolve this before editing:"
    printf '%s\n' "$output" | head -n 3
fi
exit 0
