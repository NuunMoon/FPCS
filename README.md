# Beagle SPI FPGA Programmer

This workspace contains two crates:

- `fpga-core` — a low-level library that implements timing-sensitive programming and SPI/GPIO helpers.
- `fpga-cli` — a small CLI that uses `fpga-core` to program a device from the command line.

Overview
--------
The goal is to program an iCE40 / IceBreaker devboard from a Beagle-like system using SPI and GPIO lines. The `ice40_example` folder contains example files and build steps for generating the `.bin` used to program the FPGA. This project assumes you've wired the SPI pins and two GPIOs (reset and chip-select) between the host and the devboard.

Important: timing-sensitive code
--------------------------------
The programming sequence requires specific sleep timings. The library preserves the original timings from the working reference program. Do not change these values unless you fully understand the FPGA's programming requirements and have tested the result on hardware.

Usage
-----
Build the workspace:

```bash
cargo build --workspace
```

Run the CLI (defaults match the original working program):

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

Safety
------
- Ensure you have the correct pin wiring. Wrong connections can damage hardware.
- Run the CLI as a user with permission to access the SPI device and GPIO sysfs paths (typically root or via udev rules).

Future work
-----------
- Add trait-based board support in `fpga-core` so other boards can be added without changing the CLI.
- Add unit tests and integration tests that mock SPI/GPIO for CI.
