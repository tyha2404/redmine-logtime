# redmine-logtime Constitution

These principles govern every feature.

## Core Principles

### I. Spec First

- A feature MUST have a reviewed `spec.md` before its plan, and a reviewed `plan.md` before its code.
- The spec says what the user gets and why. Every acceptance scenario MUST be something a test or a named manual check
  can prove.
- When the code has to differ from the spec, the spec is changed first, with the user's agreement.

### II. Test First (NON-NEGOTIABLE)

- No production code is written before a test that needs it has been seen to fail. `scripts/tdd` records the red and the
  green run of every test task.
- A feature is tested at three levels: unit tests for its logic, integration tests with the real services it uses, and at
  least one e2e test per user story through the product's real entrance. Leaving a level out needs a reason in `plan.md`
  that the user has reviewed.
- The cycle is red, green, refactor: one behavior at a time, the least code that passes, then a cleanup with the tests
  passing.
- A bug fix MUST start with a test that reproduces the bug.
- A test MUST NOT be weakened, skipped or deleted to make it pass. A test that skipped itself proves nothing.
- Spikes, documentation, packaging and pure styling need no test. Spike code is thrown away, not kept.

### III. Safe by Default

- Secrets and personal data MUST NOT reach the repository, logs or error messages.
- Input from outside is checked where it enters, and permissions are enforced on the server.
- Error messages say what the user can do next. Raw errors go to the log.

## Quality Gate

`scripts/tdd gate` MUST pass before a feature is called finished. The final report says what was and was not checked by
hand in the running product.

## Governance

This constitution goes before other working habits. A plan that breaks a principle MUST justify it under Complexity
Tracking, and the user decides. Changes to this file raise its version: major for a removed or redefined principle,
minor for a new one, patch for wording.

**Version**: 1.0.0 | **Ratified**: 2026-12-28 | **Last Amended**: 2026-12-28
