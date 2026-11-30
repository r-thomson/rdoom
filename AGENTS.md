# AGENTS.md

## Important Documents

* [`README.md`](./README.md): General project overview and tech stack. Read whenever broader context is needed.
* [`ARCHITECTURE.md`](./ARCHITECTURE.md): High-level system architecture and codemap. Read before doing cross-cutting work.
* [`CONTRIBUTING.md`](./CONTRIBUTING.md): Instructions and coding conventions for contributors. Read before making code changes.

Additionally, each crate has its own `README.md` with more crate-specific details.

## General Guidance

* Find simple and elegant solutions; don't over-engineer.
* When writing temporary/placeholder code, clearly mark it with a TODO comment.
* Avoid these common Rust anti-patterns:
	* Excessive cloning to satisfy the borrow checker
	* `Deref` polymorphism
