# Developer documentation

This checkout is the **CrabGame** fork of [Aetheria](https://github.com/3Vynia/Aetheria). The original browser game lives at the repository root. The Rust remake has its own workspace and desktop preview under `remake/`; the upstream content importer is still a proposal.

| Start here | What it covers |
| --- | --- |
| [Browser game reference](game/README.md) | As-built rules and state for every major system, with a screen map, source links and test coverage. |
| [Browser game bug audit](game/bug-audit.md) | Reproduced defects, likely bugs, unclear intent and audit coverage across the original game. |
| [Browser game architecture](architecture.md) | Local setup, app boot, the game loop, saves and where to make changes. |
| [Parity plan and behavior contracts](parity/README.md) | What the one-for-one Rust port must match before the true remake starts; includes the Hunting Lodge contract. |
| [Pre-build parity audits](parity/pre-build-audit.md) | Original rules/test results, observed first-run flow, UI references and gaps still to capture. |
| [Rust remake](../remake/README.md) | Native GPUI preview, SpacetimeDB module, workspace layout and shared assets. |
| [Remake engine design](remake-engine.md) | Aetheria's simulation and offline behavior, what to preserve, and how to build the Rust engine from the rules up. |
| [Upstream content assessment](upstream-content-assessment.md) | Which Aetheria definitions can be normalized, where runtime behavior is mixed into the data, and what the existing tests cover. |
| [Proposed upstream content importer](upstream-content-importer.md) | Extraction, Rust validation, review and approval, and a fixture-only first milestone. |
| [Project README](../README.md) | Player-facing overview, screenshots and translation instructions. |

The existing [release notes](releases/), [screenshots](screenshots/) and translation progress graphics ([light](translations-light.svg), [dark](translations-dark.svg)) stay in place. The release workflow looks for `docs/releases/<tag>.md` by name.
