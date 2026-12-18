---
name: defer-work
description: Record work that cannot be finished now (a pin, a workaround, a missing feature). Use instead of leaving a TODO or a silent hack.
---
# Defer work properly

1. Prefer doing it properly now. Defer only if it is blocked by something outside this repo or clearly out of scope.
2. Open a GitHub issue: title says what remains; body says why it is deferred, a concrete "Done when" condition,
   and the requirement IDs and acceptance criteria it leaves open. Label it with the phase of those requirements.
3. Reference the issue in a code comment at the exact spot (`// Tracked in #12: ...`) and in the PR description,
   under Deferred work and next to the acceptance criterion it leaves open.
4. Deferring a Must requirement past its phase is a cut: it needs the project owner's approval under section 3.6.
5. Never disable a test, lint or check to get green.
