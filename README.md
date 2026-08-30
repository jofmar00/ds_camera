# ds_recorder

Embedded Rust (`no_std`) proof of concept for the Nintendo DSi: uses the
console's cameras to show a live preview, with the A button toggling between
the inner and outer camera.

Built on top of [libnds](https://github.com/blocksds/libnds) via
[libnds-sys](https://github.com/SeleDreams/libnds-sys), compiled with
BlocksDS/Wonderful and `cargo-nds`.

## Demo

<!-- TODO: add a video of the preview running on hardware/emulator -->

## Usage

Press A to switch cameras.
