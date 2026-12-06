# levels Crate

While the `wad` crate handles parsing the map lumps in a WAD file, this crate is responsible for compiling them into an actual, usable map.

## Terminology

* **Vertex:** A single (x, y) point in the map
* **Line:** A straight line connecting two vertices
* **Side:** The wall definition for the front or back of a line
* **Sector:** An area enclosed by sides with a floor and ceiling
* **Subsector:** A convex, closed, non-overlapping area belonging to one sector
* **Thing:** A place where a mobj may be placed at runtime

## Architecture

Each level is split into two parts:

* `Level` contains all the parts of the map that can't change at runtime, like vertex positions or thing locations.
* `LevelState` contains parts of the map that can change, like floor/ceiling heights or textures.

This design reduces the amount of shared mutable state, and reduces the amount of data uploaded to the GPU after the initial load.

## Subsectors

In Doom's map format, a sector's boundaries are defined very loosely. Maps often have sectors that are unclosed, overlapping, or non-contiguous. This makes working directly with sectors' lines/vertices infeasible. Instead, during compilation, each sector is divided into subsectors, which are guaranteed to have the following properties:

* Subsectors are always non-overlapping.
* Subsectors are always convex (within rounding).
* Subsectors always have at least 3 vertices.
* A subsector's edges are always nonzero length.
* Subsectors always exactly cover their (closed) sector.

In this model, a **sector** is really just a set of shared properties (floor/ceiling heights, textures, etc.), while **subsectors** are the concrete map geometry. Anything that needs a sector's area (like a point-in-sector check) uses its subsectors instead.

Rather than sub-dividing each sector's outline separately, the whole map is divided up at once along its lines. This happens in three steps:

1. **Partition.** The map is repeatedly split along its own lines, building a [BSP tree][Binary Space Partitioning], until every piece is convex and bordered by one sector's sides, or can't be split any further.
2. **Weld.** Each piece's corners are merged into the level's vertex list, so neighboring pieces share vertices. Any vertex lying along a piece's edge is added to it, so there are no gaps or T-junctions where pieces meet.
3. **Assign.** Each piece goes to the sector on the inner side of its surrounding lines, so it doesn't matter whether a sector's lines form a sensible shape.

The BSP tree is kept (minus any pieces that welded down to nothing) and used for "subsector at point" operations. Because the BSP covers the whole plane, sectors "bleed" into void space, similarly to vanilla.

[Binary Space Partitioning]: https://en.wikipedia.org/wiki/Binary_space_partitioning
