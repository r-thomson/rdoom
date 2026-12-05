# AGENTS.md

rdoom is a re-implementation of DOOM (1993) in stable Rust.

## Project Goals

* Play through The Ultimate Doom in its entirety, plus limit-removing PWADS.
* Look like Doom: 256-color palette, COLORMAP light ramps, and accurate distance fade, all done on the GPU.
* Feel like a modern shooter: full mouse look, uncapped framerate, arbitrary resolutions, full mobj z-clipping.
* Utilize modern game development practices, with a simple, modular architecture.

### Non-Goals

* Preserving all of Doom's limitations, bugs, and quirks
* Directly translating id's C code to Rust
* Supporting demos, which rely on bit-exact determinism

## Important Documents

* @ARCHITECTURE.md: High-level system architecture and codemap.
* @CONTRIBUTING.md: Coding conventions and how to contribute.

## General Guidance

* Find simple and elegant solutions; don't over-engineer.
* Don't default to id's original approach; determine the best solution for *this* project.
* When writing temporary/placeholder code, clearly mark it with a TODO comment.
* Avoid these common Rust anti-patterns:
	* Excessive cloning to satisfy the borrow checker
	* `Deref` polymorphism
