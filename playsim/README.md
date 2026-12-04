# playsim Crate

The game simulation. It takes in the player's intent, advances the simulation one tic at a time, and reports the result.

## Terminology

* **Tic:** One step of the simulation; nominally 1/35th of a second.
* **Map unit:** Arbitrary unit of distance used in Doom maps; equal in size to one texture pixel.
* **Thinker:** Anything that runs once per tic: a mobj, mover or light.
* **Mobj:** A map object: monsters, projectiles, decorations, etc.
* **Mover:** A sector mover: doors, crushers, stair builders, etc.
* **Light:** A sector light effect, like flickering or pulsing.

## Architecture

`World` is the crate's entry point, representing the total state of one level. Its main method, `tic()`, advances the simulation by one tic.

A single `Vec<Thinker>` holds all thinkers in creation order (to preserve tic order), while each type of thinker is stored in a generational arena (`utils::arena`). Thinkers are always referenced via their arena ID (`MobjId`, `MoverId`, `LightId`), never a pointer.
