use clap::{Parser, ValueEnum};
use fpga_core::{program_fpga, ProgramOptions, Board};
use std::process;

/// Simple CLI for programming an Icebreaker-like devboard over SPI.
#[derive(Parser, Debug)]
#[command(author, version, about)]
struct Args {
    /// Path to the binary to program
    #[arg(short, long, default_value = "/home/debian/dual_blink.bin")]
    binary: String,

    /// SPI device to use
    #[arg(short, long, default_value = "/dev/spidev0.0")]
    spi: String,

    /// Reset GPIO pin number
    #[arg(long, default_value_t = 51u64)]
    reset_pin: u64,

    /// Chip-select GPIO pin number
    #[arg(long, default_value_t = 5u64)]
    cs_pin: u64,

    /// Board type to program
    #[arg(long, value_enum, default_value_t = BoardChoice::Icebreaker)]
    board: BoardChoice,
}

#[derive(ValueEnum, Clone, Debug)]
enum BoardChoice {
    Icebreaker,
    Spartan,
}

fn main() {
    let args = Args::parse();

    let opts = ProgramOptions {
        binary_path: &args.binary,
        spi_device: &args.spi,
        reset_pin: args.reset_pin,
        cs_pin: args.cs_pin,
    };

    // Map clap enum to internal Board
    let board = match args.board {
        BoardChoice::Icebreaker => Board::Icebreaker,
        BoardChoice::Spartan => Board::XilinxSpartan,
    };

    match program_fpga(board, &opts) {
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
