# Architecture Overview

## Crates

To enforce clear architectural boundaries, the project is organized into modular crates:

* `rdoom` Main executable. Handles the main loop, windowing, player input, etc.
* `playsim` Game simulation. Responsible for processing each tic of gameplay.
* `renderer` wgpu-based renderer.
* `wad`: WAD file and lump parsing. Bytes in, structs out.
* `utils`: General-purpose utilities — "library-like" code.
