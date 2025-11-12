use clap::{Parser, Subcommand, ArgAction};
use std::process;
use fpga_cli::{program_fpga, spi_send, spi_receive, spi_read_write, wait_interrupt_and_readwrite};
use fpga_cli::config::{Board, ProgramOptions, GpioConfig, SpiConfig, SpiMode};

fn parse_hex_bytes(s: &str) -> Result<Vec<u8>, String> {
    let s = s.trim();
    if s.is_empty() {
        return Ok(Vec::new());
    }

    // If the input contains commas or whitespace, treat it as a list of tokens like "0x02,0x03,0x04" or "02 03 04"
    if s.contains(',') || s.contains(char::is_whitespace) {
        s.split(|c: char| c == ',' || c.is_whitespace())
            .filter(|t| !t.is_empty())
            .map(|tok| {
                let tok = tok.trim();
                let tok = tok
                    .strip_prefix("0x")
                    .or_else(|| tok.strip_prefix("0X"))
                    .unwrap_or(tok);
                if tok.is_empty() || tok.len() > 2 {
                    return Err(format!("invalid byte token '{}'", tok));
                }
                u8::from_str_radix(tok, 16)
                    .map_err(|e| format!("invalid hex byte '{}': {}", tok, e))
            })
            .collect()
    } else {
        // Otherwise treat it as a contiguous hex string like "020304" or "0x020304"
        let s = s
            .strip_prefix("0x")
            .or_else(|| s.strip_prefix("0X"))
            .unwrap_or(s);
        if s.len() % 2 != 0 {
            return Err("hex string must have even length".into());
        }
        (0..s.len())
            .step_by(2)
            .map(|i| u8::from_str_radix(&s[i..i + 2], 16).map_err(|e| e.to_string()))
            .collect()
    }
}

fn bytes_to_hex(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len()*2);
    for b in bytes { out.push_str(&format!("{:02x}", b)); }
    out
}


/// CLI for programming and SPI communication with FPGA devboards.
#[derive(Parser, Debug)]
#[command(author, version, about)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

/// Common SPI options shared between commands
#[derive(Parser, Debug, Clone)]
pub struct SpiArgs {
    #[arg(short, long, default_value = "/dev/spidev0.0")]
    pub device: String,
    #[arg(long, default_value_t = 10_000_000u32)]
    pub speed_hz: u32,
    /// Transmit MSB first (default: LSB first if not set)
    #[arg(long, default_value_t = false, action = ArgAction::SetTrue)]
    pub msb_first: bool,
}

#[derive(Parser, Debug, Clone)]
pub struct CsPinArgs {
    /// Chip-select (CS) pin number
    #[arg(long, default_value_t = 5u32)]
    pub pin: u32,

    /// GPIO chip for CS pin
    #[arg(short, long, default_value = "/dev/gpiochip0")]
    pub chip: String,
}


#[derive(Subcommand, Debug)]
enum Commands {
    /// Program the FPGA with a binary file
    Program {
        #[arg(short, long, default_value = "/home/debian/dual_blink.bin")]
        binary: String,
        #[command(flatten)]
        spi: SpiArgs,
        #[command(flatten)]
        cs: CsPinArgs,
        #[arg(long, default_value_t = 19u32)]
        reset_pin: u32,
        #[arg(short, long, default_value = "/dev/gpiochip1")]
        reset_chip: String,
        #[arg(long, value_enum, default_value_t = Board::Icebreaker)]
        board: Board,
    },
    /// Send data over SPI
    Send {
        #[command(flatten)]
        spi: SpiArgs,
        #[command(flatten)]
        cs: CsPinArgs,
        /// Data to send (hex string, e.g. "deadbeef")
        #[arg(short, long)]
        bytes: String,
    },
    /// Receive data from SPI
    Receive {
        #[command(flatten)]
        spi: SpiArgs,
        #[command(flatten)]
        cs: CsPinArgs,
        /// Number of bytes to read
        #[arg(short, long)]
        len: usize,
    },
    /// Full-duplex SPI transfer: send data and receive response simultaneously
    ReadWrite {
        #[command(flatten)]
        spi: SpiArgs,
        #[command(flatten)]
        cs: CsPinArgs,
        /// Data to send (hex string, e.g. "deadbeef")
        #[arg(short, long)]
        bytes: String,
    },
    /// Wait for interrupt on pin, then perform SPI read/write
    WaitInterrupt {
        #[command(flatten)]
        spi: SpiArgs,
        #[command(flatten)]
        cs: CsPinArgs,
        /// Interrupt pin number (default: 15 for chip 1)
        #[arg(long, default_value_t = 15u32)]
        intr_pin: u32,
        #[arg(long, default_value = "/dev/gpiochip0")]
        intr_chip: String,
        /// Data to send (hex string, e.g. "deadbeef")
        #[arg(short, long)]
        data: String,
    },
}

fn make_spi_config<'a>(device: &'a str, speed_hz: u32, msb_first: bool) -> SpiConfig<'a> {
    SpiConfig {
        device,
        speed_hz,
        mode: SpiMode::Mode1, // could param if needed
        bits_per_word: 8,
        msb_first,
    }
}

fn make_gpio_output<'a>(line: u32, chip: &'a str) -> GpioConfig<'a> {
    GpioConfig {
        line,
        chip,
        direction: gpio_cdev::LineRequestFlags::OUTPUT,
        event_request_flags: None,
    }
}


fn main() {
    let cli = Cli::parse();
    match cli.command {
        Commands::Program { binary, spi, cs, reset_pin, reset_chip, board } => {
            let opts = ProgramOptions {
                board,
                binary_path: &binary,
                reset_gpio: make_gpio_output(reset_pin, &reset_chip),
                cs_gpio: make_gpio_output(cs.pin, &cs.chip),
                spi_config: make_spi_config(&spi.device, spi.speed_hz, false),
            };
            match program_fpga(&opts) {
                Ok(bytes) => {
                    println!("Programmed {} bytes successfully", bytes);
                    process::exit(0);
                }
                Err(e) => {
                    eprintln!("Programming failed: {}", e);
                    process::exit(2);
                }
            }
        }
        Commands::Send { spi, cs, bytes } => {
            let bytes = match parse_hex_bytes(&bytes) {
                Ok(b) => b,
                Err(e) => { eprintln!("Invalid hex data: {}", e); process::exit(2); }
            };

            let cs_gpio = make_gpio_output(cs.pin, &cs.chip);
            let spi_config = make_spi_config(&spi.device, spi.speed_hz, spi.msb_first);
            match spi_send(&spi_config, cs_gpio, &bytes) {
                Ok(n) => { println!("Sent {} bytes: {}", n, bytes_to_hex(&bytes)); process::exit(0); }
                Err(e) => { eprintln!("SPI send failed: {}", e); process::exit(2); }
            }
        }
        Commands::Receive { spi, cs, len } => {
            let cs_gpio = make_gpio_output(cs.pin, &cs.chip);
            let spi_config = make_spi_config(&spi.device, spi.speed_hz, spi.msb_first);
            match spi_receive(&spi_config, cs_gpio, len) {
                Ok(buf) => { println!("Received {} bytes: {}", buf.len(), bytes_to_hex(&buf)); process::exit(0); }
                Err(e) => { eprintln!("SPI receive failed: {}", e); process::exit(2); }
            }
        }
        Commands::ReadWrite { spi, cs, bytes } => {
            let cs_gpio = make_gpio_output(cs.pin, &cs.chip);
            let spi_config = make_spi_config(&spi.device, spi.speed_hz, spi.msb_first);
            let bytes = match parse_hex_bytes(&bytes) {
                Ok(b) => b,
                Err(e) => { eprintln!("Invalid hex data: {}", e); process::exit(2); }
            };
            match spi_read_write(&spi_config, cs_gpio, &bytes) {
                Ok(buf) => { println!("Received {} bytes: {}", buf.len(), bytes_to_hex(&buf)); process::exit(0); }
                Err(e) => { eprintln!("SPI read/write failed: {}", e); process::exit(2); }
            }
        }
        Commands::WaitInterrupt { spi, cs, intr_pin, intr_chip, data } => {
            let intr_gpio = make_gpio_output(intr_pin, &intr_chip);
            let cs_gpio = make_gpio_output(cs.pin, &cs.chip);
            let spi_config = make_spi_config(&spi.device, spi.speed_hz, spi.msb_first);
            let bytes = match parse_hex_bytes(&data) {
                Ok(b) => b,
                Err(e) => { eprintln!("Invalid hex data: {}", e); process::exit(2); }
            };
            match wait_interrupt_and_readwrite(&spi_config, cs_gpio, intr_gpio, &bytes) {
                Ok(buf) => { println!("Interrupt triggered! Received {} bytes: {}", buf.len(), bytes_to_hex(&buf)); process::exit(0); }
                Err(e) => { eprintln!("Wait interrupt failed: {}", e); process::exit(2); }
            }
        }
    }
}
