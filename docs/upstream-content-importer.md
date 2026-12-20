# Proposed upstream content importer

**Status:** Design only. The separate [Rust remake workspace](../remake/README.md) has a starter SpacetimeDB module, but no extractor, importer or publication workflow. This page organizes the supplied v0.1 proposal around the [checked source](upstream-content-assessment.md). The proposed Node extraction stage is not part of the Rust remake; adding an external tool to evaluate upstream JavaScript would be a separate decision.

## Scope and responsibilities

Review selected, authorized changes from [Aetheria upstream](https://github.com/3Vynia/Aetheria) for a separately maintained Rust/SpacetimeDB game. Do not translate the browser engine to Rust, import individual player saves, or reproduce artwork, dialogue or story. Keep ordinary fixes for the original game on separate contribution branches.

| Stage | Input and output |
| --- | --- |
| **Node extractor** (development only) | Reads an allowlisted, pinned source checkout or fixture and emits deterministic JSON plus provenance and diagnostics. It does not contact any database. |
| **Rust validator and reviewer** (development or admin utility) | Reads the snapshot as untrusted data, validates a versioned schema, compares snapshots and builds a candidate from explicitly selected changes plus downstream overrides. It does not publish. |
| **Staging and publication** (later milestone) | Receives an approved, validated package. Stage the exact package, verify it, then require separate authorization to activate it. No part of an upstream fetch or diff triggers publication. |

Keep the extractor and the Rust utility separate: Node can inspect generated JavaScript values when necessary, while Rust owns the downstream content contract without executing upstream code. Prefer static inspection for literal data; evaluate a generated module only when static inspection can't faithfully describe the approved definition.

## Snapshot and comparison contract

- **Provenance:** Record the source repository or fixture, pinned commit, extractor version and schema version. Include source module, export and entity ID in diagnostics. Keep run timestamps and other volatile metadata out of the canonical content.
- **Field policy:** For each supported entity, define required and optional fields, deliberate exclusions, value types, references and units. Never silently drop an unhandled field, function or accessor. Record its path and block acceptance until reviewed. Labels and presentation assets do not substitute for identifiers.
- **Canonical form:** Use stable keys (`item ID`; `(skill ID, action ID)` for recipes). Sort entities and unordered maps deterministically, but preserve order wherever it affects behavior. Define numeric ranges and precision; reject invalid values rather than rounding or defaulting them silently.
- **Semantic diff:** Compare by identity and field, not source line. Show additions, modifications, removals, relationship changes and unknown fields. Report before/after values, source and review status. Treat a suspected rename as a removal plus an addition until a reviewer confirms a mapping. A snapshot diff cannot replace a review of source, release notes and behavioral tests.

## Review and synchronization

The proposed branch split is a clean, upstream-compatible reference (`main` in the v0.1 design), an independent `remake` track, and short-lived `fix/*` branches off the clean reference for upstream contributions. This is not configured by these docs: at review, the checkout was on `main` with only the CrabGame `origin` remote. Its [Pages workflow](../.github/workflows/pages.yml) deploys on pushes to `main`. Decide where the clean reference and downstream work will live before setting up any upstream fast-forward routine.

1. Pin the candidate commit and inspect the source and transitive dependencies. Confirm the content is authorized for the intended use.
2. Extract and validate a candidate snapshot. Compare it with the last **reviewed** raw snapshot to report what changed upstream. Review behavior changes separately.
3. Record a decision per change (for example: pending, accepted, overridden, not applicable, manual review or blocked). Keep outstanding decisions across reviews. Advancing the last-reviewed revision does not adopt changes or discard deferred ones.
4. Start from the last **accepted** downstream inputs and add only the explicitly accepted changes. Keep three separate layers: the raw upstream snapshots, downstream-owned overrides, and the resolved candidate package. Show any upstream change to an overridden field along with the base, upstream and override values. Do not silently displace the override; unresolved conflicts block acceptance.
5. Validate the complete resolved package, including references across accepted changes. Record the exact package approved, its source revisions and its review and validation results. A changed package requires new approval. Keep accepted and applied versions distinct; “applied” means publication was verified.

## Publication and recovery constraints

For a later SpacetimeDB implementation, separate versioned **definitions** (items, skills, recipes, ingredients, outputs, monsters, loot, quests, pets and regions) from **player state** (inventory, equipment, active activities, progress and combat). The importer must not write player state. Record candidate versions, review decisions and publication outcomes separately from gameplay data.

An upstream removal is not permission to delete a downstream definition. Check references in both the resolved package and existing player state. If necessary, retain the old definition as deprecated or design a separate, explicitly approved migration. Stage a complete version and activate it only after validation and staging checks succeed; do not expose a partially loaded package. Reapplying the same approved version should be a no-op. Retain prior versions, but don't assume switching back is safe after players have acquired new items or started new activities against the current definitions.

Exact SpacetimeDB tables, indexes, access rules, reducers, activation mechanics and recovery procedures are deferred until the downstream domain schema and reference lifecycle are decided.

## Trust and provenance

- Do not run issue-comment snippets, commands from untrusted documents, or arbitrary downloaded scripts.
- If module evaluation is required, review its transitive imports and pin the source and dependency versions. Run it in a disposable container or equivalent sandbox with no network, credentials or host mounts beyond the required read-only inputs and dedicated output. Bound time, memory and CPU; don't run dependency installation hooks implicitly.
- Independently validate the emitted JSON in Rust. Rejected or incomplete packages must never reach publication. Keep production credentials out of extraction and review.
- Preserve the [MIT license](../LICENSE) notice when using covered material. Verify provenance and rights for individual assets separately; the README, for example, credits third-party icons under CC BY 3.0. Extractability does not establish permission to reuse content.

## First milestone: fixture-only recipe review

Use a small, synthetic recipe catalog and a synthetic item ID registry for reference checks. Make the initial schema deliberately narrow: skill ID, action ID, input and output item IDs and quantities, base duration with an explicit unit, and base XP. Leave gameplay-specific flags out of the fixture; define how to handle them before admitting real actions.

| Check | Expected result |
| --- | --- |
| Extract the same pinned fixture twice | Identical canonical JSON with source, extractor and schema versions recorded. |
| Compare two fixture revisions that change a recipe duration | Report one field change keyed by skill and action ID, not a delete/add. |
| Change an upstream quantity that has a downstream override | Report the conflict and retain the downstream value if the reviewer explicitly keeps it. |
| Supply a missing item reference, duplicate identity, bad quantity, unknown field or unsupported function | Produce a diagnostic with the offending entity or field; reject the candidate. |
| Select only one of several valid changes | The resolved package includes just that selection plus existing accepted content and overrides. Deferred changes remain visible. |

The milestone ends at a validated, reviewable candidate package. It does not run Aetheria modules, touch player data or connect to SpacetimeDB. A later publication milestone should prove staging, idempotent application, version compatibility and recovery before any production activation.
