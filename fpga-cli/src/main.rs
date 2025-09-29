use clap::{Parser, Subcommand, ValueEnum};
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
        #[arg(long, default_value_t = 51u64)]
        reset_pin: u64,
        #[arg(long, default_value_t = 5u64)]
        cs_pin: u64,
        #[arg(long, value_enum, default_value_t = BoardChoice::Icebreaker)]
        board: BoardChoice,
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


#[derive(ValueEnum, Clone, Debug)]
enum BoardChoice {
    Icebreaker,
    Spartan,
}


fn main() {
    let cli = Cli::parse();
    match cli.command {
        Commands::Program { binary, spi, reset_pin, cs_pin, board } => {
            let opts = ProgramOptions {
                binary_path: &binary,
                spi_device: &spi,
                reset_pin,
                cs_pin,
            };
            let board = match board {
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
