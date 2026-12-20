---
name: defer-work
description: Record work that cannot be finished now (a pin, a workaround, a missing feature). Use instead of leaving a TODO or a silent hack.
---
# Defer work properly

1. Prefer doing it properly now. Defer only if it is blocked by something outside this repo or clearly out of scope.
2. Open a GitHub issue: title says what remains; body says why it is deferred and a concrete "Done when" condition.
3. Reference the issue in a code comment at the exact spot (`// Tracked in #12: ...`) and in the PR description.
4. Never disable a test, lint or check to get green.
