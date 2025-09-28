use std::fs::File;
use std::io::{self, Read, Write};
use std::path::Path;
use std::thread;
use std::time::Duration;
use spidev::{Spidev, SpidevOptions, SpiModeFlags};

/// Simple GPIO control used by the programming routine.
pub struct Gpio {
    value_path: String,
    direction_path: String,
}

impl Gpio {
    /// Create a new GPIO by its pin number and set direction to out.
    pub fn new(pin: u64) -> io::Result<Gpio> {
        let gpio = Gpio {
            value_path: format!("/sys/class/gpio/gpio{}/value", pin),
            direction_path: format!("/sys/class/gpio/gpio{}/direction", pin),
        };
        // If the gpio folder doesn't exist, try to export it first.
        if !Path::new(&gpio.direction_path).exists() {
            // Try to export the gpio. If export fails (already exported, permission,
            // etc.) we'll continue and attempt to open the direction file which will
            // return a meaningful error.
            if let Ok(mut export) = File::create("/sys/class/gpio/export") {
                let _ = write!(export, "{}", pin);
                // Give the kernel a short moment to create the gpioN entries.
                thread::sleep(Duration::from_millis(10));
            }
        }

        let mut file = File::create(&gpio.direction_path)?;
        write!(file, "out")?;
        Ok(gpio)
    }

    /// Set the gpio value (0 or 1).
    pub fn set_value(&self, value: u8) -> io::Result<()> {
        let mut file = File::create(&self.value_path)?;
        write!(file, "{}", value)?;
        Ok(())
    }
}

/// Helper that prepares GPIOs used by the programmer. This will attempt to
/// export the pins via sysfs (if necessary) and set their direction to "out".
///
/// Currently this function uses the sysfs GPIO interface. In the future it
/// could accept a backend parameter to switch to the character-device API.
pub fn prepare_gpios(reset_pin: u64, cs_pin: u64) -> io::Result<()> {
    // Attempt to create the Gpio objects which will export and set direction.
    // We ignore the returned objects here since callers will create their own
    // Gpio instances when programming (or we could return them in a follow-up).
    let _ = Gpio::new(reset_pin)?;
    let _ = Gpio::new(cs_pin)?;
    Ok(())
}

/// Programming options and parameters.
pub struct ProgramOptions<'a> {
    pub binary_path: &'a str,
    pub spi_device: &'a str,
    pub reset_pin: u64,
    pub cs_pin: u64,
}

/// Supported board types. Add new boards here as needed.
#[derive(Debug, Clone, Copy)]
pub enum Board {
    Icebreaker,
    XilinxSpartan,
}

/// Board-specific operations. Implementations perform programming sequences,
/// and later can contain SPI communication or interrupt handling logic.
pub trait BoardOps {
    fn program(&self, opts: &ProgramOptions) -> io::Result<usize>;
}

impl BoardOps for Board {
    fn program(&self, opts: &ProgramOptions) -> io::Result<usize> {
        match self {
            Board::Icebreaker => program_icebreaker(opts),
            Board::XilinxSpartan => program_xilinx_spartan(opts),
        }
    }
}

/// Program the given `board` using the provided options.
pub fn program_fpga(board: Board, opts: &ProgramOptions) -> io::Result<usize> {
    board.program(opts)
}

// --- board implementations ---

/// Programming sequence for the Lattice iCE40 (Icebreaker) board.
fn program_icebreaker(opts: &ProgramOptions) -> io::Result<usize> {
    // Initialize GPIO pins (also sets direction to output)
    let reset_pin = Gpio::new(opts.reset_pin)?;
    let cs_pin = Gpio::new(opts.cs_pin)?;

    // Open the binary file
    let mut file = File::open(opts.binary_path)?;

    // Open SPI device
    let mut spi = Spidev::open(opts.spi_device)?;

    // Configure SPI (same as original)
    let options = SpidevOptions::new()
        .bits_per_word(8)
        .max_speed_hz(1_000_000)
        .mode(SpiModeFlags::SPI_MODE_0)
        .build();
    spi.configure(&options)?;

    // Reset sequence per original specifications
    // Set RST and CS both to 0
    reset_pin.set_value(0)?;  // Assert reset (low)
    cs_pin.set_value(0)?;     // Assert CS (low)

    // Wait at least 1000 microseconds (1 millisecond)
    thread::sleep(Duration::from_micros(1000));

    // Set RST to 1
    reset_pin.set_value(1)?;  // Release reset (high)

    // Wait at least 2000 microseconds (2 milliseconds)
    thread::sleep(Duration::from_micros(2000));

    // Write the binary data to SPI
    let mut buffer = [0; 4096]; // 4KB chunks
    let mut total_bytes = 0;
    loop {
        let bytes_read = file.read(&mut buffer)?;
        if bytes_read == 0 {
            break;
        }
        spi.write(&buffer[0..bytes_read])?;
        total_bytes += bytes_read;
    }

    // Write small number of dummy bytes (kept as 20 here to match the original changed value)
    let dummy_bytes = vec![0u8; 20];
    spi.write(&dummy_bytes)?;

    // Release CS
    cs_pin.set_value(1)?;

    Ok(total_bytes)
}

/// Programming for a Xilinx Spartan board. For now this is a placeholder that
/// performs a simple sleep to emulate a programming delay. Replace with the
/// real sequence when available.
fn program_xilinx_spartan(_opts: &ProgramOptions) -> io::Result<usize> {
    // TODO: implement real programming sequence for Spartan. Keep this simple
    // placeholder so callers can select the board type and later extend
    // communication paths.
    thread::sleep(Duration::from_millis(50));
    Ok(0)
}
