use std::fs::File;
use std::io::{self, Read, Write};
use std::thread;
use std::time::Duration;

// Fontos: LineRequestFlags-et is importálni kell
use gpio_cdev::{Chip, EventRequestFlags, LineEventHandle, LineHandle, LineRequestFlags};
use spidev::{Spidev, SpidevOptions, SpidevTransfer};

pub mod config;
use config::{Board, ProgramOptions, GpioConfig, SpiConfig};

// Wrapper structs - Hasznos absztrakció a gpio_cdev fölé
pub struct Gpio {
    pub handle: LineHandle,
}

pub struct GpioEvent {
    pub events: LineEventHandle,
}

/// Helper az external error-ok std::io::Error-ra konvertálásához
fn os_err<E: std::error::Error + Send + Sync + 'static>(e: E) -> io::Error {
    io::Error::new(io::ErrorKind::Other, e)
}

/// Bit sorrend megfordítása, ha nem MSB first
fn apply_bit_order(data: &[u8], msb_first: bool) -> Vec<u8> {
    if msb_first {
        data.to_vec()
    } else {
        data.iter().map(|&b| b.reverse_bits()).collect()
    }
}

impl Gpio {
    /// GPIO kimenet kérése.
    /// Érték szerint (by value) veszi át a configot, hogy a nem másolható
    /// flag-eket (EventRequestFlags) birtokba vehesse.
    pub fn new(config: GpioConfig) -> io::Result<Self> {
        let mut chip = Chip::new(&config.chip).map_err(os_err)?;
        let line = chip.get_line(config.line).map_err(os_err)?;

        let handle = line
            .request(config.direction, 0, "fpga-cli")
            .map_err(os_err)?;

        Ok(Gpio { handle })
    }

    pub fn set_value(&self, value: u8) -> io::Result<()> {
        self.handle.set_value(value).map_err(os_err)
    }

    #[allow(dead_code)]
    pub fn get_value(&self) -> io::Result<u8> {
        self.handle.get_value().map_err(os_err)
    }
}

impl GpioEvent {
    /// GPIO interrupt kérése.
    pub fn new(config: GpioConfig) -> io::Result<Self> {
        let mut chip = Chip::new(&config.chip).map_err(os_err)?;
        let line = chip.get_line(config.line).map_err(os_err)?;

        // Event figyelés beállítása
        let events = line
            .events(
                LineRequestFlags::INPUT, // Interrupt csak bemeneten lehet
                config.event_request_flags.unwrap_or(EventRequestFlags::RISING_EDGE),
                "fpga-intr"
            )
            .map_err(os_err)?;

        Ok(GpioEvent { events })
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

/// Lattice iCE40 (Icebreaker) programozási szekvencia.
fn program_icebreaker(opts: &ProgramOptions) -> io::Result<usize> {
    // Clone gpio flags because GpioConfig contains non-Copy types
    let reset_conf = GpioConfig {
        line: opts.reset_gpio.line,
        chip: opts.reset_gpio.chip.clone(),
        direction: opts.reset_gpio.direction.clone(),
        event_request_flags: None,
    };

    let cs_conf = GpioConfig {
        line: opts.cs_gpio.line,
        chip: opts.cs_gpio.chip.clone(),
        direction: opts.cs_gpio.direction.clone(),
        event_request_flags: None,
    };

    // GPIO-k inicializálása (unwrap helyett ?)
    let reset_pin = Gpio::new(reset_conf)?;
    let cs_pin = Gpio::new(cs_conf)?;

    // SPI megnyitása
    let mut spi = open_spi(&opts.spi_config)?;

    // Open the binary file
    let mut file = File::open(&opts.binary_path)?;
    let mut data = Vec::new();
    let total_bytes = file.read_to_end(&mut data)?;

    // Set RST and CS both to 0
    cs_pin.set_value(0)?;     // Assert CS (low)
    reset_pin.set_value(0)?;  // Assert reset (low)
    // Wait at least 1000 microseconds (1 millisecond)
    thread::sleep(Duration::from_micros(1000));
    // Set RST to 1
    reset_pin.set_value(1)?;  // Release reset (high)
    // Wait at least 2000 microseconds (2 milliseconds)
    thread::sleep(Duration::from_micros(2000));
    // Toggle CS to 1
    cs_pin.set_value(1)?;     // Assert CS (low)
    // Write the binary data to SPI
    spi.write(&data)?;

    // Write small number of dummy bytes
    let dummy_bytes = vec![0u8; 20];
    spi.write(&dummy_bytes)?;
    // Wait until CDONE is high
    //thread::sleep(Duration::from_secs(1));
    Ok(total_bytes)
}

fn program_xilinx_spartan(_opts: &ProgramOptions) -> io::Result<usize> {
    // Placeholder
    thread::sleep(Duration::from_millis(50));
    Ok(0)
}

fn open_spi(spi_config: &SpiConfig) -> io::Result<Spidev> {
    let mut spi = Spidev::open(&spi_config.device)?;
    let options = SpidevOptions::new()
        .bits_per_word(spi_config.bits_per_word)
        .max_speed_hz(spi_config.speed_hz)
        .mode(spi_config.mode.into())
        .build();
    spi.configure(&options)?;
    Ok(spi)
}

/// Send raw bytes over SPI, toggling CS via chardev GPIO
pub fn spi_send(spi_config: &SpiConfig, cs_gpio: GpioConfig, data: &[u8]) -> io::Result<usize> {
    let cs = Gpio::new(cs_gpio)?;
    let mut spi = open_spi(&spi_config)?;
    let send_data = apply_bit_order(data, spi_config.msb_first);
    cs.set_value(0)?;
    spi.write(&send_data)?;
    cs.set_value(1)?;
    Ok(data.len())
}

/// Receive bytes over SPI, toggling CS via chardev GPIO
pub fn spi_receive(spi_config: &SpiConfig, cs_gpio: GpioConfig, len: usize) -> io::Result<Vec<u8>> {
    let cs = Gpio::new(cs_gpio)?;
    let mut spi = open_spi(&spi_config)?;
    let mut buf = vec![0u8; len];
    cs.set_value(0)?;
    spi.read(&mut buf)?;
    cs.set_value(1)?;
    // Apply bit order transformation to received data
    let result = apply_bit_order(&buf, spi_config.msb_first);
    Ok(result)
}

/// Full-duplex SPI transfer: send and receive data simultaneously
pub fn spi_read_write(spi_config: &SpiConfig, cs_gpio: GpioConfig, tx_data: &[u8]) -> io::Result<Vec<u8>> {
    let cs = Gpio::new(cs_gpio)?;
    let spi = open_spi(&spi_config)?;

    let send_data = apply_bit_order(tx_data, spi_config.msb_first);
    let mut rx_buf = vec![0u8; tx_data.len()];
    let mut transfer = SpidevTransfer::read_write(&send_data, &mut rx_buf);

    cs.set_value(0)?;
    spi.transfer(&mut transfer)?;
    cs.set_value(1)?;

    let result = apply_bit_order(&rx_buf, spi_config.msb_first);
    Ok(result)
}

/// Wait for a rising edge on interrupt pin, then perform SPI read/write
pub fn wait_interrupt_and_readwrite(
    spi_config: &SpiConfig,
    cs_gpio: GpioConfig,
    intr_gpio: GpioConfig,
    tx_data: &[u8]
) -> io::Result<Vec<u8>> {
    println!("Waiting for rising edge on interrupt pin {}...", intr_gpio.line);

    // Interrupt pin inicializálása
    let mut intr_event = GpioEvent::new(intr_gpio)?;

    // Wait for the event using iterator interface
    if let Some(event_result) = intr_event.events.next() {
        match event_result {
            Ok(_) => {
                println!("Rising edge detected!");
                println!("Performing SPI read/write...");
                return spi_read_write(spi_config, cs_gpio, tx_data);
            }
            Err(e) => {
                return Err(io::Error::new(io::ErrorKind::Other, format!("Event wait error: {}", e)));
            }
        }
    }

    Err(io::Error::new(io::ErrorKind::Other, "Event stream ended unexpectedly"))
}
