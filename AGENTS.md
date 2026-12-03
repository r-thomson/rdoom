# AGENTS.md

## Important Documents

* @ARCHITECTURE.md: High-level system architecture and codemap.
* @CONTRIBUTING.md: Coding conventions and how to contribute.

## General Guidance

* Find simple and elegant solutions; don't over-engineer.
* When writing temporary/placeholder code, clearly mark it with a TODO comment.
* Avoid these common Rust anti-patterns:
	* Excessive cloning to satisfy the borrow checker
	* `Deref` polymorphism
