use clap::{Parser, Subcommand};
use fpga_core::{program_fpga, ProgramOptions, Board};
use std::process;


/// CLI for programming and SPI communication with FPGA devboards.
#[derive(Parser, Debug)]
#[command(author, version, about)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand, Debug)]
enum Commands {
    /// Program the FPGA with a binary file
    Program {
        #[arg(short, long, default_value = "/home/debian/dual_blink.bin")]
        binary: String,

        #[arg(short, long, default_value = "/dev/spidev0.0")]
        spi: String,

        #[arg(long, default_value_t = 19u32)]
        reset_pin: u32,

        #[arg(short, long, default_value = "/dev/gpiochip1")]
        reset_chip: String,

        #[arg(long, default_value_t = 5u32)]
        cs_pin: u32,

        #[arg(short, long, default_value = "/dev/gpiochip0")]
        cs_chip: String,

        #[arg(long, value_enum, default_value_t = Board::Icebreaker)]
        board: Board,
    },
    /// Send data over SPI
    Send {
        #[arg(short, long, default_value = "/dev/spidev0.0")]
        spi: String,
        /// Data to send (hex string, e.g. "deadbeef")
        #[arg(short, long)]
        data: String,
    },
    /// Receive data from SPI
    Receive {
        #[arg(short, long, default_value = "/dev/spidev0.0")]
        spi: String,
        /// Number of bytes to read
        #[arg(short, long)]
        len: usize,
    },
}


fn main() {
    let cli = Cli::parse();
    match cli.command {
        Commands::Program { binary, spi, reset_pin, reset_chip, cs_pin, cs_chip, board } => {
            let opts = ProgramOptions {
                binary_path: &binary,
                spi_device: &spi,
                reset_pin,
                reset_chip: &reset_chip,
                cs_pin,
                cs_chip: &cs_chip,
                board,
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
        Commands::Send { spi: _spi, data: _data } => {
            println!("Send command not yet implemented in CLI. Will use fpga-core in future.");
            process::exit(1);
        }
        Commands::Receive { spi: _spi, len: _len } => {
            println!("Receive command not yet implemented in CLI. Will use fpga-core in future.");
            process::exit(1);
        }
    }
}
