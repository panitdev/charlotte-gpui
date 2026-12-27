# Charlotte GPUI

Read PORTING_PLAN.md for scope and acceptance criteria. Track work in Beads (bd).
Run `bd ready --type task` to find unblocked work and `bd show <id>` for details.
Claim work with `bd update <id> --claim`. Record verification and close completed
tasks with `bd close <id> --reason "..."`. Use `bd prime` for workflow help.

Preserve Charlotte interaction semantics. Evaluate Liquid Glass against native
motion, optical quality and frame cost using the plan's Switch experiment.

Ship a single library crate, `charlotte-gpui`, with one root Cargo.toml and one
release version. Follow ZeroVer: stay on 0.x, raise x for any breaking change
(including a new GPUI 0.x) and y for compatible ones. Organize components and
shared code as Rust modules. Gate Labs behind the opt-in `labs` feature and keep
the gallery in examples/gallery.rs.

Work in phase order. Group checks and run them alongside subsequent work.
Manual interaction and performance checks are optional, tracked separately
under the verification label, and never block the next phase. Record skipped
checks explicitly. For each task, export with `bd export -o .beads/issues.jsonl`
and commit its changes and Beads snapshot separately, including the ID in the
commit message.
