# Contribution Guidelines

## Coding Style

This project uses rustfmt (`cargo fmt`) and Clippy (`cargo clippy`). Checked-in code should be formatted and have no warnings/errors.

## Documentation Style

Ideally, code should be made self-documenting. Documentation comments should be added whenever the item's contract can't be derived from just its signature.

* Use `///` for item-level docs, and `//!` for file-level docs.
* Begin with a short summary of the item, written in third-person present tense: "Returns the length…", not "Return the length…".
* Leave a blank `///` line between the summary and any additional details.
* Code examples should be runnable as doctests. Tag any non-Rust code blocks so rustdoc ignores them.
