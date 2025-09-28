use clap::Parser;
use fpga_core::{program_fpga, BoardOps, ProgramOptions};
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

    /// Board type to program: icebreaker or xilinx_spartan
    #[arg(long, default_value = "icebreaker")]
    board: String,
}

fn main() {
    let args = Args::parse();

    let opts = ProgramOptions {
        binary_path: &args.binary,
        spi_device: &args.spi,
        reset_pin: args.reset_pin,
        cs_pin: args.cs_pin,
    };

    // Parse board selection
    let board = match args.board.as_str() {
        "icebreaker" => fpga_core::Board::Icebreaker,
        "xilinx_spartan" | "spartan" => fpga_core::Board::XilinxSpartan,
        other => {
            eprintln!(
                "Unknown board: {}. Supported: icebreaker, xilinx_spartan",
                other
            );
            process::exit(3);
        }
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
