use std::fs::File;
use std::io::{self, Read, Write};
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

/// Programming options and parameters.
pub struct ProgramOptions<'a> {
    pub binary_path: &'a str,
    pub spi_device: &'a str,
    pub reset_pin: u64,
    pub cs_pin: u64,
}

/// Program the FPGA with the binary at `binary_path` using the provided SPI device and GPIO pins.
///
/// WARNING: This function preserves the exact sleep timings from the original working program.
pub fn program_fpga(opts: &ProgramOptions) -> io::Result<usize> {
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
