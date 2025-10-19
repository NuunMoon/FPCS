use std::fs::File;
use std::io::{self, Read, Write};
use std::thread;
use std::time::Duration;
use spidev::{Spidev, SpidevOptions, SpiModeFlags, SpidevTransfer};
use clap::ValueEnum;
use gpio_cdev::{Chip, LineHandle, LineRequestFlags, EventRequestFlags};


/// Apply bit ordering to data: if msb_first is false, reverse bits in each byte
fn apply_bit_order(data: &[u8], msb_first: bool) -> Vec<u8> {
    if msb_first {
        data.to_vec()
    } else {
        data.iter().map(|&b| b.reverse_bits()).collect()
    }
}

// --- IO Abstractions ---

pub struct Gpio {
    handle: LineHandle,
}

#[derive(Debug, Clone, Copy, ValueEnum)]
pub enum Board {
    Icebreaker,
    XilinxSpartan,
}

pub struct ProgramOptions<'a> {
    pub binary_path: &'a str,
    pub spi_device: &'a str,
    pub spi_speed_hz: u32,
    pub reset_pin: u32,
    pub reset_chip: &'a str,
    pub cs_pin: u32,
    pub cs_chip: &'a str,
    pub board: Board,
}

fn os_err<E: std::error::Error + Send + Sync + 'static>(e: E) -> io::Error {
    io::Error::new(io::ErrorKind::Other, e)
}

impl Gpio {
    /// Request a GPIO line as output via the chardev interface.
    pub fn new(line: u32, chip: &str, direction: LineRequestFlags) -> io::Result<Gpio> {
        // Open default chip; in future make this configurable if needed.
        let mut chip = Chip::new(chip).map_err(os_err)?;
        let line = chip.get_line(line).map_err(os_err)?;
        let handle = line
            .request(direction, 0, "fpga-core")
            .map_err(os_err)?;
        Ok(Gpio { handle })
    }

    /// Set value of the GPIO pin, only works if line is output
    pub fn set_value(&self, value: u8) -> io::Result<()> {
        self.handle.set_value(value).map_err(os_err)
    }

    /// Read value of the GPIO pin, only works if line is input
    pub fn get_value(&self) -> io::Result<()> {
        self.handle.get_value().map_err(os_err).map(|_| ())
    }
}

trait BoardOps {
    fn program(&self, opts: &ProgramOptions) -> io::Result<usize>;
}

impl BoardOps for Board {
    fn program(&self, opts: &ProgramOptions) -> io::Result<usize> {
        match opts.board {
            Board::Icebreaker => program_icebreaker(opts),
            Board::XilinxSpartan => program_xilinx_spartan(opts),
        }
    }
}

pub fn program_fpga(opts: &ProgramOptions) -> io::Result<usize> {
    opts.board.program(opts)
}

/// Programming sequence for the Lattice iCE40 (Icebreaker) board.
fn program_icebreaker(opts: &ProgramOptions) -> io::Result<usize> {
    // Initialize GPIO pins using chardev backend
    let reset_pin = Gpio::new(opts.reset_pin, opts.reset_chip, LineRequestFlags::OUTPUT)?;
    let cs_pin = Gpio::new(opts.cs_pin, opts.cs_chip, LineRequestFlags::OUTPUT)?;

    // Open the binary file
    let mut file = File::open(opts.binary_path)?;

    // Open and configure SPI device
    let mut spi = open_spi(opts.spi_device, opts.spi_speed_hz)?;

    // Set RST and CS both to 0
    cs_pin.set_value(0)?;     // Assert CS (low)
    reset_pin.set_value(0)?;  // Assert reset (low)


    // Wait at least 1000 microseconds (1 millisecond)
    thread::sleep(Duration::from_micros(1000));

    // Set RST to 1
    reset_pin.set_value(1)?;  // Release reset (high)

    // Wait at least 2000 microseconds (2 milliseconds)
    thread::sleep(Duration::from_micros(2000));

    // Toggle CS to 0
    cs_pin.set_value(1)?;     // Assert CS (low)
    // Write the binary data to SPI
    // Read the entire file into a buffer first
    let mut data = Vec::new();
    let total_bytes = file.read_to_end(&mut data)?;
    spi.write(&data)?;

    // Write small number of dummy bytes (kept as 20 here to match the original changed value)
    let dummy_bytes = vec![0u8; 100];
    spi.write(&dummy_bytes)?;

    // Wait until CDONE is high
    thread::sleep(Duration::from_secs(1));

    //let dummy_bytes = vec![0u8; 100];
    //spi.write(&dummy_bytes)?;

    // Release CS
    //cs_pin.set_value(1)?;

    Ok(total_bytes)
}

fn program_xilinx_spartan(_opts: &ProgramOptions) -> io::Result<usize> {
    // TODO: implement real programming sequence for Spartan. Keep this simple
    // placeholder so callers can select the board type and later extend
    // communication paths.
    thread::sleep(Duration::from_millis(50));
    Ok(0)
}

fn open_spi(spi_device: &str, speed_hz: u32) -> io::Result<Spidev> {
    let mut spi = Spidev::open(spi_device)?;
    let options = SpidevOptions::new()
        .bits_per_word(8)
        .max_speed_hz(speed_hz)
        .mode(SpiModeFlags::SPI_MODE_1)
        .build();
    spi.configure(&options)?;
    Ok(spi)
}

/// Send raw bytes over SPI, toggling CS via chardev GPIO
pub fn spi_send(spi_device: &str, speed_hz: u32, msb_first: bool, cs_pin: u32, cs_chip: &str, data: &[u8]) -> io::Result<usize> {
    let cs = Gpio::new(cs_pin, cs_chip, LineRequestFlags::OUTPUT)?;
    let mut spi = open_spi(spi_device, speed_hz)?;
    let send_data = apply_bit_order(data, msb_first);
    cs.set_value(0)?;
    thread::sleep(Duration::from_millis(1000));
    spi.write(&send_data)?;
    thread::sleep(Duration::from_millis(1000));
    cs.set_value(1)?;
    Ok(data.len())
}

/// Receive bytes over SPI, toggling CS via chardev GPIO
pub fn spi_receive(spi_device: &str, speed_hz: u32, msb_first: bool, cs_pin: u32, cs_chip: &str, len: usize) -> io::Result<Vec<u8>> {
    let cs = Gpio::new(cs_pin, cs_chip, LineRequestFlags::OUTPUT)?;
    let mut spi = open_spi(spi_device, speed_hz)?;
    let mut buf = vec![0u8; len];
    cs.set_value(0)?;
    spi.read(&mut buf)?;
    cs.set_value(1)?;
    // Apply bit order transformation to received data
    let result = apply_bit_order(&buf, msb_first);
    Ok(result)
}

/// Full-duplex SPI transfer: send and receive data simultaneously
pub fn spi_read_write(spi_device: &str, speed_hz: u32, msb_first: bool, cs_pin: u32, cs_chip: &str, tx_data: &[u8]) -> io::Result<Vec<u8>> {
    let cs = Gpio::new(cs_pin, cs_chip, LineRequestFlags::OUTPUT)?;
    let spi = open_spi(spi_device, speed_hz)?;

    // Apply bit order transformation to transmit data
    let send_data = apply_bit_order(tx_data, msb_first);

    // Create buffer for received data
    let mut rx_buf = vec![0u8; tx_data.len()];

    // Create transfer struct for full-duplex operation
    let mut transfer = SpidevTransfer::read_write(&send_data, &mut rx_buf);

    cs.set_value(0)?;
    spi.transfer(&mut transfer)?;
    cs.set_value(1)?;

    // Apply bit order transformation to received data
    let result = apply_bit_order(&rx_buf, msb_first);
    Ok(result)
}

/// Wait for a rising edge on interrupt pin, then perform SPI read/write
pub fn wait_interrupt_and_readwrite(
    intr_pin: u32,
    intr_chip: &str,
    spi_device: &str,
    speed_hz: u32,
    msb_first: bool,
    cs_pin: u32,
    cs_chip: &str,
    tx_data: &[u8],
) -> io::Result<Vec<u8>> {
    // Set up interrupt pin for rising edge detection
    let mut chip = Chip::new(intr_chip).map_err(os_err)?;
    let line = chip.get_line(intr_pin).map_err(os_err)?;

    // Request the line for events on rising edge
    let mut events = line
        .events(
            LineRequestFlags::INPUT,
            EventRequestFlags::RISING_EDGE,
            "fpga-interrupt"
        )
        .map_err(os_err)?;

    println!("Waiting for rising edge on interrupt pin {}...", intr_pin);

    // Wait for the rising edge event using the iterator interface
    for event in &mut events {
        match event {
            Ok(_event) => {
                println!("Rising edge detected!");

                // Perform the SPI read/write operation
                println!("Performing SPI read/write...");
                return spi_read_write(spi_device, speed_hz, msb_first, cs_pin, cs_chip, tx_data);
            }
            Err(e) => {
                return Err(io::Error::new(io::ErrorKind::Other, format!("Event error: {}", e)));
            }
        }
    }

    Err(io::Error::new(io::ErrorKind::Other, "No events received"))
}
