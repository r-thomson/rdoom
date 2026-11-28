# levels Crate

While the `wad` crate handles parsing the map lumps in a WAD file, this crate is responsible for compiling them into an actual, usable map.

## Terminology

* **Vertex:** A single (x, y) point in the map
* **Line:** A straight line connecting two vertices
* **Side:** The wall definition for the front or back of a line
* **Sector:** An area enclosed by sides with a floor and ceiling
* **Thing:** A place where a mobj may be placed at runtime

## Architecture

Each level is split into two parts:

* `Level` contains all the parts of the map that can't change at runtime, like vertex positions or thing locations.
* `LevelState` contains parts of the map that can change, like floor/ceiling heights or textures.

This design reduces the amount of shared mutable state, and reduces the amount of data uploaded to the GPU after the initial load.
