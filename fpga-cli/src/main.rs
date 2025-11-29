use clap::{Parser, Subcommand, ArgAction};
use anyhow::{Context, Result, bail};
use std::path::PathBuf;

use fpga_cli::{program_fpga, spi_send, spi_receive, spi_read_write, wait_interrupt_and_readwrite};
use fpga_cli::config::{Board, ProgramOptions, GpioConfig, SpiConfig, SpiMode};

mod app_config;
use app_config::AppConfig;

// --- HEX PARSING HELPERS ---

fn parse_hex_string(s: &str) -> Result<Vec<u8>> {
    let s = s.trim();
    if s.is_empty() { return Ok(Vec::new()); }

    if s.contains(',') || s.contains(char::is_whitespace) {
        let mut bytes = Vec::new();
        let tokens = s.split(|c: char| c == ',' || c.is_whitespace());
        for tok in tokens {
            let tok = tok.trim();
            if tok.is_empty() { continue; }
            let clean_tok = tok.strip_prefix("0x").or_else(|| tok.strip_prefix("0X")).unwrap_or(tok);
            let byte = u8::from_str_radix(clean_tok, 16).with_context(|| format!("Invalid hex: '{}'", tok))?;
            bytes.push(byte);
        }
        Ok(bytes)
    } else {
        let clean_s = s.strip_prefix("0x").or_else(|| s.strip_prefix("0X")).unwrap_or(s);
        let bytes = hex::decode(clean_s).context("Failed to parse contiguous hex string")?;
        Ok(bytes)
    }
}

fn bytes_to_hex(bytes: &[u8]) -> String { hex::encode(bytes) }

// --- DATA RESOLVER ---

/// Takes user input (which might be a raw hex string OR a named command)
/// and returns the actual bytes.
fn resolve_bytes(input: &str, config: &AppConfig) -> Result<Vec<u8>> {
    // 1. Check if the input matches a key in the config 'commands' section
    if let Some(commands) = &config.commands {
        if let Some(command_str) = commands.get(input) {
            // Found a named command! Parse the value from the config.
            return parse_hex_string(command_str)
                .with_context(|| format!("Failed to parse hex string for command '{}'", input));
        }
    }

    // 2. If not found in config, assume it is raw hex input
    parse_hex_string(input)
        .with_context(|| format!("Input '{}' is neither a valid known command nor valid hex", input))
}


// --- CLI STRUCTS ---

#[derive(Parser, Debug)]
#[command(author, version, about)]
struct Cli {
    #[arg(long, global = true)]
    config: Option<PathBuf>,

    #[command(subcommand)]
    command: Commands,
}

#[derive(Parser, Debug, Clone)]
pub struct SpiArgs {
    #[arg(short, long)]
    pub device: Option<String>,
    #[arg(long)]
    pub speed_hz: Option<u32>,
    #[arg(long, action = ArgAction::SetTrue)]
    pub msb_first: bool,
}

#[derive(Parser, Debug, Clone)]
pub struct CsPinArgs {
    #[arg(long)]
    pub pin: Option<u32>,
    #[arg(short, long)]
    pub chip: Option<String>,
}

#[derive(Subcommand, Debug)]
enum Commands {
    Program {
        #[arg(short, long)]
        binary: Option<PathBuf>,
        #[command(flatten)]
        spi: SpiArgs,
        #[command(flatten)]
        cs: CsPinArgs,
        #[arg(long)]
        reset_pin: Option<u32>,
        #[arg(short, long)]
        reset_chip: Option<String>,
        #[arg(long, value_enum, default_value_t = Board::Icebreaker)]
        board: Board,
    },
    Send {
        #[command(flatten)]
        spi: SpiArgs,
        #[command(flatten)]
        cs: CsPinArgs,

        /// Hex string (e.g., "0x01,0x02") OR a command name defined in config
        #[arg(short, long)] // Changed from 'bytes' to match logic, but argument name is still --bytes or -b
        bytes: String,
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

        /// Hex string (e.g., "0x01,0x02") OR a command name defined in config
        #[arg(short, long)] // Changed input type to String
        bytes: String,
    },
    WaitInterrupt {
        #[command(flatten)]
        spi: SpiArgs,
        #[command(flatten)]
        cs: CsPinArgs,
        #[arg(long)]
        intr_pin: Option<u32>,
        #[arg(long)]
        intr_chip: Option<String>,

        /// Hex string (e.g., "0x01,0x02") OR a command name defined in config
        #[arg(short, long)] // Changed input type to String
        data: String,
    },
}

// --- MERGING LOGIC ---

fn resolve_spi(cli: &SpiArgs, cfg: &AppConfig) -> SpiConfig {
    let device = cli.device.clone()
        .or_else(|| cfg.spi.as_ref().and_then(|s| s.device.clone()))
        .unwrap_or_else(|| "/dev/spidev0.0".to_string());

    let speed_hz = cli.speed_hz
        .or_else(|| cfg.spi.as_ref().and_then(|s| s.speed_hz))
        .unwrap_or(10_000_000);

    let msb_first = if cli.msb_first { true } else {
        cfg.spi.as_ref().and_then(|s| s.msb_first).unwrap_or(false)
    };

    SpiConfig { device, speed_hz, mode: SpiMode::Mode1, bits_per_word: 8, msb_first }
}

fn resolve_cs(cli: &CsPinArgs, cfg: &AppConfig) -> GpioConfig {
    let pin = cli.pin
        .or_else(|| cfg.cs.as_ref().and_then(|c| c.pin))
        .unwrap_or(5);

    let chip = cli.chip.clone()
        .or_else(|| cfg.cs.as_ref().and_then(|c| c.chip.clone()))
        .unwrap_or_else(|| "/dev/gpiochip0".to_string());

    make_gpio_output(pin, chip)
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
    let app_config = AppConfig::load(cli.config.as_ref())?;

    match cli.command {
        Commands::Program { binary, spi, cs, reset_pin, reset_chip, board } => {
            let binary_path = binary.unwrap_or_else(|| PathBuf::from("/home/debian/dual_blink.bin"));
            let r_pin = reset_pin.or_else(|| app_config.defaults.as_ref().and_then(|d| d.reset_pin)).unwrap_or(19);
            let r_chip = reset_chip.or_else(|| app_config.defaults.as_ref().and_then(|d| d.reset_chip.clone())).unwrap_or_else(|| "/dev/gpiochip1".to_string());

            let opts = ProgramOptions {
                board,
                binary_path,
                reset_gpio: make_gpio_output(r_pin, r_chip),
                cs_gpio: resolve_cs(&cs, &app_config),
                spi_config: resolve_spi(&spi, &app_config),
            };
            let bytes = program_fpga(&opts).context("Failed to program FPGA")?;
            println!("Programmed {} bytes successfully", bytes);
        }
        Commands::Send { spi, cs, bytes } => {
            let data = resolve_bytes(&bytes, &app_config)?; // RESOLVE HERE
            let n = spi_send(&resolve_spi(&spi, &app_config), resolve_cs(&cs, &app_config), &data)?;
            println!("Sent {} bytes: {}", n, bytes_to_hex(&data));
        }
        Commands::Receive { spi, cs, len } => {
            let buf = spi_receive(&resolve_spi(&spi, &app_config), resolve_cs(&cs, &app_config), len)?;
            println!("Received {} bytes: {}", buf.len(), bytes_to_hex(&buf));
        }
        Commands::ReadWrite { spi, cs, bytes } => {
            let data = resolve_bytes(&bytes, &app_config)?; // RESOLVE HERE
            let buf = spi_read_write(&resolve_spi(&spi, &app_config), resolve_cs(&cs, &app_config), &data)?;
            println!("Received {} bytes: {}", buf.len(), bytes_to_hex(&buf));
        }
        Commands::WaitInterrupt { spi, cs, intr_pin, intr_chip, data } => {
            let bytes_to_send = resolve_bytes(&data, &app_config)?; // RESOLVE HERE
            let i_pin = intr_pin.or_else(|| app_config.defaults.as_ref().and_then(|d| d.intr_pin)).unwrap_or(15);
            let i_chip = intr_chip.or_else(|| app_config.defaults.as_ref().and_then(|d| d.intr_chip.clone())).unwrap_or_else(|| "/dev/gpiochip0".to_string());

            let buf = wait_interrupt_and_readwrite(
                &resolve_spi(&spi, &app_config),
                resolve_cs(&cs, &app_config),
                make_gpio_input(i_pin, i_chip),
                &bytes_to_send
            )?;
            println!("Interrupt triggered! Received {} bytes: {}", buf.len(), bytes_to_hex(&buf));
        }
    }
    Ok(())
}
