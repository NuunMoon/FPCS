# Beagle SPI FPGA Programmer

This workspace contains two crates:

- `fpga-core` — a low-level library that implements timing-sensitive programming and SPI/GPIO helpers.
- `fpga-cli` — a small CLI that uses `fpga-core` to program a device from the command line.

Overview
--------
The goal is to program FPGA's (currently only an iCE40 / IceBreaker devboard) from a Beagle-like system using SPI and GPIO lines. The `ice40_example` folder contains example files and build steps for generating the `.bin` used to program the FPGA. This project assumes you've wired the SPI pins and two GPIOs (reset and chip-select) between the host and the devboard.

Important: timing-sensitive code
--------------------------------
The programming sequence requires specific sleep timings. The library preserves the original timings from the working reference program. Do not change these values unless you fully understand the FPGA's programming requirements and have tested the result on hardware.

Usage
-----
Build the workspace:

```bash
FPCSS — FPGA Programmer & Communication over SPI

This workspace provides a small Rust-based toolchain to program and communicate with FPGAs (example: Lattice iCE40 / IceBreaker) over SPI from a Beagle or other Linux host.

What is included
- `fpga-core/` — low-level, timing-sensitive programming routines and simple GPIO helpers.
- `fpga-cli/`  — a tiny command-line tool that uses `fpga-core` to program a binary image over SPI.
- `ice40_example/` — example bitstream files and helper scripts for generating and flashing an iCE40 image.

Quick overview
--------------
The programmer opens an SPI device (e.g. `/dev/spidev0.0`), toggles two GPIOs (reset and chip-select) via the sysfs GPIO interface, and streams the binary image to the FPGA using the SPI device. The timing used in `fpga-core` follows a known-good reference; avoid changing sleep timings unless you have hardware to test.

Wiring (typical)
-----------------
Wire the host SPI pins to the FPGA's programming pins. On a Beagle-like board the pins usually are:

- SPI MOSI -> FPGA SDI / SI
- SPI MISO -> FPGA SDO / SO (if used)
- SPI SCLK -> FPGA CLK
- A GPIO -> FPGA nCS (chip select for programming)
- A GPIO -> FPGA nRST (reset)

Check your board's schematics for exact pin numbers. On Linux use `/dev/spidevX.Y` for the SPI device and the numeric GPIO IDs for sysfs (for example: `51` and `5` in the project's defaults).

Build
-----
Build the entire workspace with Cargo:

```bash
cargo build --workspace
```

Run locally (example)
---------------------
The CLI accepts arguments for the binary to program, the SPI device, reset pin and CS pin. Example that matches the original defaults:

```bash
./target/debug/fpga-cli \
  --binary /home/debian/blink_green.bin \
  --spi /dev/spidev0.0 \
  --reset-pin 51 \
  --cs-pin 5
```

See `ice40_example/` for instructions on generating the binary (`.bin`) to be programmed.

Handy commands
--------------

Build & run on the Beagle (debug):

```bash
cargo beagle-cli
```

Build & run in release mode (faster on the target):

```bash
cargo beagle-cli --release
```

Pass extra arguments to the remote binary by using `--` after the cargo command. For example, to program a different binary path and pins:

```bash
cargo beagle-cli -- --binary /home/debian/myprog.bin --reset-pin 50 --cs-pin 6
```

If you prefer to build locally then copy/run manually:

```bash
cargo build -p fpga-cli --target armv7-unknown-linux-musleabihf --release
rsync target/armv7-unknown-linux-musleabihf/release/fpga-cli dev:/tmp/runner/
ssh dev '/tmp/runner/fpga-cli --binary /home/debian/blink_green.bin --spi /dev/spidev0.0 --reset-pin 51 --cs-pin 5'
```

Notes and safety
----------------
- The programming routine in `fpga-core` uses precise sleeps and SPI timing. Don't change them unless you understand the FPGA programming requirements and can test on hardware.
- Running the CLI requires permission to access SPI and GPIO sysfs (usually root or appropriate udev rules).
- Incorrect wiring can damage hardware — double-check connections and voltages.

Files of interest
-----------------
- `fpga-core/src/lib.rs` — implementation of GPIO, SPI setup, and the programming sequence.
- `fpga-cli/src/main.rs`  — small CLI that selects board type and calls into `fpga-core`.
- `ice40_example/`        — example binaries and scripts used for testing and generating bitstreams.

Next steps
----------
- Add SPI communication to read/write data, and additionally to continuously read bytes.

License
-------
See the repository root or individual crates for license details.
