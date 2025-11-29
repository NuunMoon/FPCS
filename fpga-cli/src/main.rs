use clap::{Parser, Subcommand, ArgAction};
use anyhow::{Context, Result, bail};
use std::path::PathBuf;

// Assuming these are defined in your lib.rs
use fpga_cli::{program_fpga, spi_send, spi_receive, spi_read_write, wait_interrupt_and_readwrite};
use fpga_cli::config::{Board, ProgramOptions, GpioConfig, SpiConfig, SpiMode};

/// Wrapper to make clap treat the parsed bytes as a single argument object
#[derive(Debug, Clone)]
struct HexData(Vec<u8>);

/// Custom parser that handles "0xAA, 0xBB" or "deadbeef"
fn parse_hex_string(s: &str) -> Result<HexData> {
    let s = s.trim();
    if s.is_empty() {
        return Ok(HexData(Vec::new()));
    }

    // Case 1: Delimited list (comma or space)
    if s.contains(',') || s.contains(char::is_whitespace) {
        let mut bytes = Vec::new();
        let tokens = s.split(|c: char| c == ',' || c.is_whitespace());

        for tok in tokens {
            let tok = tok.trim();
            if tok.is_empty() { continue; }

            let clean_tok = tok.strip_prefix("0x").or_else(|| tok.strip_prefix("0X")).unwrap_or(tok);

            let byte = u8::from_str_radix(clean_tok, 16)
                .with_context(|| format!("Invalid hex byte token: '{}'", tok))?;
            bytes.push(byte);
        }
        Ok(HexData(bytes))
    }
    // Case 2: Contiguous hex string
    else {
        let clean_s = s.strip_prefix("0x").or_else(|| s.strip_prefix("0X")).unwrap_or(s);
        // Use the 'hex' crate here since you added it to Cargo.toml
        let bytes = hex::decode(clean_s)
            .with_context(|| format!("Failed to parse contiguous hex string: '{}'", clean_s))?;
        Ok(HexData(bytes))
    }
}

fn bytes_to_hex(bytes: &[u8]) -> String {
    // hex::encode is simpler than manual iteration
    hex::encode(bytes)
}

#[derive(Parser, Debug)]
#[command(author, version, about)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Parser, Debug, Clone)]
pub struct SpiArgs {
    #[arg(short, long, default_value = "/dev/spidev0.0")]
    pub device: String,
    #[arg(long, default_value_t = 10_000_000)]
    pub speed_hz: u32,
    #[arg(long, default_value_t = false, action = ArgAction::SetTrue)]
    pub msb_first: bool,
}

#[derive(Parser, Debug, Clone)]
pub struct CsPinArgs {
    #[arg(long, default_value_t = 5)]
    pub pin: u32,
    #[arg(short, long, default_value = "/dev/gpiochip0")]
    pub chip: String,
}

#[derive(Subcommand, Debug)]
enum Commands {
    Program {
        #[arg(short, long, default_value = "/home/debian/dual_blink.bin")]
        binary: PathBuf,
        #[command(flatten)]
        spi: SpiArgs,
        #[command(flatten)]
        cs: CsPinArgs,
        #[arg(long, default_value_t = 19)]
        reset_pin: u32,
        #[arg(short, long, default_value = "/dev/gpiochip1")]
        reset_chip: String,
        #[arg(long, value_enum, default_value_t = Board::Icebreaker)]
        board: Board,
    },
    Send {
        #[command(flatten)]
        spi: SpiArgs,
        #[command(flatten)]
        cs: CsPinArgs,
        // CHANGED: Use HexData wrapper
        #[arg(short, long, value_parser = parse_hex_string)]
        bytes: HexData,
    },
    Receive {
        #[command(flatten)]
        spi: SpiArgs,
        #[command(flatten)]
        cs: CsPinArgs,
        #[arg(short, long)]
        len: usize,
    },
    ReadWrite {
        #[command(flatten)]
        spi: SpiArgs,
        #[command(flatten)]
        cs: CsPinArgs,
        // CHANGED: Use HexData wrapper
        #[arg(short, long, value_parser = parse_hex_string)]
        bytes: HexData,
    },
    WaitInterrupt {
        #[command(flatten)]
        spi: SpiArgs,
        #[command(flatten)]
        cs: CsPinArgs,
        #[arg(long, default_value_t = 15)]
        intr_pin: u32,
        #[arg(long, default_value = "/dev/gpiochip0")]
        intr_chip: String,
        // CHANGED: Use HexData wrapper
        #[arg(short, long, value_parser = parse_hex_string)]
        data: HexData,
    },
}

fn make_spi_config(device: String, speed_hz: u32, msb_first: bool) -> SpiConfig {
    SpiConfig {
        device,
        speed_hz,
        mode: SpiMode::Mode1,
        bits_per_word: 8,
        msb_first,
    }
}

fn make_gpio_output(line: u32, chip: String) -> GpioConfig {
    GpioConfig {
        line,
        chip,
        direction: gpio_cdev::LineRequestFlags::OUTPUT,
        event_request_flags: None,
    }
}

fn make_gpio_input(line: u32, chip: String) -> GpioConfig {
    GpioConfig {
        line,
        chip,
        direction: gpio_cdev::LineRequestFlags::INPUT,
        event_request_flags: Some(gpio_cdev::EventRequestFlags::BOTH_EDGES),
    }
}

fn main() -> Result<()> {
    let cli = Cli::parse();

    match cli.command {
        Commands::Program { binary, spi, cs, reset_pin, reset_chip, board } => {
            let opts = ProgramOptions {
                board,
                binary_path: binary,
                reset_gpio: make_gpio_output(reset_pin, reset_chip),
                cs_gpio: make_gpio_output(cs.pin, cs.chip),
                spi_config: make_spi_config(spi.device, spi.speed_hz, false),
            };

            let bytes = program_fpga(&opts).context("Failed to program FPGA")?;
            println!("Programmed {} bytes successfully", bytes);
        }
        Commands::Send { spi, cs, bytes } => {
            let cs_gpio = make_gpio_output(cs.pin, cs.chip);
            let spi_config = make_spi_config(spi.device, spi.speed_hz, spi.msb_first);

            // Access inner vector via .0
            let n = spi_send(&spi_config, cs_gpio, &bytes.0).context("SPI Send failed")?;
            println!("Sent {} bytes: {}", n, bytes_to_hex(&bytes.0));
        }
        Commands::Receive { spi, cs, len } => {
            let cs_gpio = make_gpio_output(cs.pin, cs.chip);
            let spi_config = make_spi_config(spi.device, spi.speed_hz, spi.msb_first);

            let buf = spi_receive(&spi_config, cs_gpio, len).context("SPI Receive failed")?;
            println!("Received {} bytes: {}", buf.len(), bytes_to_hex(&buf));
        }
        Commands::ReadWrite { spi, cs, bytes } => {
            let cs_gpio = make_gpio_output(cs.pin, cs.chip);
            let spi_config = make_spi_config(spi.device, spi.speed_hz, spi.msb_first);

            // Access inner vector via .0
            let buf = spi_read_write(&spi_config, cs_gpio, &bytes.0).context("SPI Read/Write failed")?;
            println!("Received {} bytes: {}", buf.len(), bytes_to_hex(&buf));
        }
        Commands::WaitInterrupt { spi, cs, intr_pin, intr_chip, data } => {
            let intr_gpio = make_gpio_input(intr_pin, intr_chip);
            let cs_gpio = make_gpio_output(cs.pin, cs.chip);
            let spi_config = make_spi_config(spi.device, spi.speed_hz, spi.msb_first);

            // Access inner vector via .0
            let buf = wait_interrupt_and_readwrite(&spi_config, cs_gpio, intr_gpio, &data.0)
                .context("Wait interrupt failed")?;

            println!("Interrupt triggered! Received {} bytes: {}", buf.len(), bytes_to_hex(&buf));
        }
    }

    Ok(())
}
