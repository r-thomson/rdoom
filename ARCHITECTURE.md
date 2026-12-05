# Architecture Overview

rdoom plays Doom IWADs and vanilla-compatible or limit-removing PWADs. The game simulation runs at a fixed 35 Hz, while a [wgpu](https://wgpu.rs)-based renderer draws at arbitrary framerates.

This is a clean-room re-implementation of Doom, not a translation of id's C code to Rust.

## Crates

To enforce clear architectural boundaries, the project is organized into modular crates:

* [`rdoom`](./rdoom): Main executable. Handles the main loop, windowing, threading, player input, etc.
* [`playsim`](./playsim): Game simulation. Responsible for processing each tic of gameplay.
* [`renderer`](./renderer): wgpu-based renderer.
* [`levels`](./levels): Validates map records and compiles them into `Level`/`LevelState`.
* `resources`: The lump stack.
* [`wad`](./wad): WAD and lump parsing. Bytes in, structs out.
* [`utils`](./utils): General-purpose utilities — "library-like" code.

This structure maintains strict separation between the simulation (`playsim`) and rendering (`renderer`) code. Additionally, lower-level crates should avoid depending on higher-level ones to keep the dependency graph simple.

See `README.md` in each of these crates for crate-specific details.

## Game Loop

The main loop operates, essentially, like this:

1. **Handle input**, like mouse movement, keypresses, or window resizing.
2. **Process tics** by calling `World.tic()`. If the game is running at full speed, this happens 35 times per second; if it's lagging, multiple tics may need to be processed each iteration.
3. **Build the next frame** based on the simulation's output. This is where interpolation happens.
4. **Render a frame** by submitting the frame input to the GPU.

The simulation runs at a fixed 35 Hz, while rendering runs as fast as the system allows. Each frame is an interpolation between the last two tics. This introduces a one-tic delay, but allows arbitrarily-high framerates. To ensure the controls remain responsive, the player's camera angle is updated each frame.
