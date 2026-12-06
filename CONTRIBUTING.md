# Contribution Guidelines

## Coding Style

This project uses rustfmt (`cargo fmt`) and Clippy (`cargo clippy`). Checked-in code should be formatted and have no warnings/errors.

## Naming Conventions

Follow the [Rust API Guidelines](https://rust-lang.github.io/api-guidelines/naming.html).

* Functions that only compute/build a value are named for what they return: `str::len()`, `iter::once()`.
* Functions that perform an effect are named with a verb phrase: `Vec::push()`, `slice::sort()`, `HashMap::clear()`.
* Constructors follow `new()` (primary), `with_*()` (secondary, extra options) and `from_*()` (type conversion).
* Conversions follow `as_*()` (cheap, borrowed), `to_*()` (expensive or owned) and `into_*()` (consumes `self`).

Choose the shortest name that's unambiguous where it's used. Names need to make sense on their own, without reading the implementation or docs.

## Documentation Style

Ideally, code should be made self-documenting. Documentation comments should be added whenever the item's contract can't be derived from just its signature.

* Use `///` for item-level docs, and `//!` for file-level docs.
* Begin with a short summary of the item, written in third-person present tense: "Returns the length…", not "Return the length…".
* Leave a blank `///` line between the summary and any additional details.
* Code examples should be runnable as doctests. Tag any non-Rust code blocks so rustdoc ignores them.
