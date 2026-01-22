# fpga-cli — FPGA Programmer & SPI Communication Tool

A Rust CLI tool to program FPGAs (Lattice iCE40 / IceBreaker) and communicate over SPI from a BeagleBone or similar Linux host.

## Features

- **Program** — Flash bitstream files to iCE40 FPGAs over SPI
- **Send** — Send raw hex bytes over SPI
- **Receive** — Read bytes from SPI
- **ReadWrite** — Full-duplex SPI transfer
- **WaitInterrupt** — Wait for GPIO interrupt then perform SPI transfer

---

## Installation

### Prerequisites

- Rust toolchain with cross-compilation support for ARM
- `yq` (for parsing TOML config)
- SSH access to your target device

### Install the cross-compilation target

```bash
rustup target add armv7-unknown-linux-musleabihf
```

---

## Development Workflow (using Cargo)

The project uses a remote runner script that automatically builds, deploys, and runs the binary on a remote target via SSH.

### 1. Configure the SSH target

Edit `remote-runner.toml` to set your target device:

```toml
[ssh]
target = "dev"
```

The `target` value should match an entry in your `~/.ssh/config`:

```
Host dev
    HostName 192.168.1.100
    User debian
    IdentityFile /home/user/.ssh/id_ed25519
```

To use a different device, either:
- Change the `target` value in `remote-runner.toml`
- Or override via environment variable: `SSH_TARGET=mydevice cargo run ...`

### 2. Build and run on the remote target

```bash
# Build and run with default config
cargo run -p fpga-cli --target armv7-unknown-linux-musleabihf --release

# Or just use
beagle-cli --release

# Pass subcommands and arguments after --
beagle-cli -- program --binary /path/to/bitstream.bin

beagle-cli -- send --bytes "0x01,0x02,0x03"

beagle-cli -- read-write --bytes init
```

### 3. Using a different target IP

Option A: Update `remote-runner.toml`:
```toml
[ssh]
target = "beagle2"
```

Option B: Use environment variable:
```bash
SSH_TARGET=beagle2 cargo run -p fpga-cli --target armv7-unknown-linux-musleabihf --release -- program
```

Option C: Use IP directly (must be in SSH config or use user@host):
```bash
SSH_TARGET=debian@192.168.1.50 cargo run -p fpga-cli --target armv7-unknown-linux-musleabihf --release -- program
```

---

## Using the Binary Directly

### 1. Build the release binary

```bash
cargo build -p fpga-cli --target armv7-unknown-linux-musleabihf --release
```

The binary will be at: `target/armv7-unknown-linux-musleabihf/release/fpga-cli`

### 2. Copy to target device

```bash
scp target/armv7-unknown-linux-musleabihf/release/fpga-cli debian@192.168.1.100:/home/debian/
scp fpga-cli/fpga_config.yaml debian@192.168.1.100:/home/debian/
```

### 3. Run on the target

```bash
ssh debian@192.168.1.100

# Program an FPGA
./fpga-cli program --binary /home/debian/blink.bin

# Send bytes
./fpga-cli send --bytes "0x01,0x02,0x03"

# Use named command from config
./fpga-cli send --bytes init

# Receive 8 bytes
./fpga-cli receive --len 8

# Full-duplex read/write
./fpga-cli read-write --bytes "AA BB CC"

# Wait for interrupt then read/write
./fpga-cli wait-interrupt --data "0x01,0x02"
```

---

## CLI Reference

### Global Options

| Option | Description |
|--------|-------------|
| `--config <PATH>` | Path to YAML config file (default: `fpga_config.yaml` next to binary) |

### Commands

#### `program`
Program a bitstream to the FPGA.

```bash
fpga-cli program [OPTIONS]

Options:
  -b, --binary <PATH>      Path to bitstream file
  -d, --device <DEVICE>    SPI device (e.g., /dev/spidev0.0)
      --speed-hz <HZ>      SPI clock speed
      --pin <PIN>          CS GPIO pin number
  -c, --chip <CHIP>        CS GPIO chip (e.g., /dev/gpiochip0)
      --reset-pin <PIN>    Reset GPIO pin number
  -r, --reset-chip <CHIP>  Reset GPIO chip
      --board <BOARD>      Board type [icebreaker, xilinx-spartan]
```

#### `send`
Send bytes over SPI.

```bash
fpga-cli send --bytes <HEX_OR_COMMAND>

# Examples:
fpga-cli send --bytes "0x01,0x02,0x03"
fpga-cli send --bytes "AA BB CC"
fpga-cli send --bytes init  # uses named command from config
```

#### `receive`
Receive bytes from SPI.

```bash
fpga-cli receive --len <LENGTH>
```

#### `read-write`
Full-duplex SPI transfer.

```bash
fpga-cli read-write --bytes <HEX_OR_COMMAND>
```

#### `wait-interrupt`
Wait for GPIO interrupt, then perform SPI read/write.

```bash
fpga-cli wait-interrupt --data <HEX_OR_COMMAND> [--intr-pin <PIN>] [--intr-chip <CHIP>]
```

---

## Configuration File

Create `fpga_config.yaml` to set defaults and define named commands:

```yaml
spi:
  device: "/dev/spidev0.0"
  speed_hz: 1000000

cs:
  pin: 5
  chip: "/dev/gpiochip0"

defaults:
  reset_pin: 19
  reset_chip: "/dev/gpiochip1"
  intr_pin: 15
  intr_chip: "/dev/gpiochip0"

commands:
  init: "0x01,0x00,0x00,0x00,0x00,0x00,0x00,0x11"
  invert: "0x02,0x38,0xAE,0x3B,0x48,0x0,0x0,0x0"
  ping: "AA BB"
```

Named commands can be used instead of raw hex:
```bash
fpga-cli send --bytes init
fpga-cli read-write --bytes invert
```

---

## Wiring

| Host (BeagleBone) | FPGA (iCE40) |
|-------------------|--------------|
| SPI MOSI | SDI / SI |
| SPI MISO | SDO / SO |
| SPI SCLK | SCK |
| GPIO (CS pin) | SS / CS |
| GPIO (Reset pin) | CRESET_B |

---

## Troubleshooting

**Permission denied on SPI/GPIO:**
```bash
sudo modprobe spidev
# Or add udev rules for persistent access
```

**SSH connection issues:**
- Verify your `~/.ssh/config` has the correct host entry
- Test with: `ssh dev echo "connected"`

**Binary not found:**
- Ensure the runner script copied both the binary and config file
- Check that the binary has execute permissions: `chmod +x fpga-cli`
