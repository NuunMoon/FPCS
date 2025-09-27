use std::fs::File;
use std::io::{self, Read, Write};
use std::thread;
use std::time::Duration;
use spidev::{Spidev, SpidevOptions, SpiModeFlags};

// Simplified GPIO control with direction setting
struct Gpio {
    pin: u64,
    value_path: String,
    direction_path: String,
}

impl Gpio {
    fn new(pin: u64) -> io::Result<Gpio> {
        let gpio = Gpio {
            pin,
            value_path: format!("/sys/class/gpio/gpio{}/value", pin),
            direction_path: format!("/sys/class/gpio/gpio{}/direction", pin),
        };
        let mut file = File::create(&gpio.direction_path)?;
        write!(file, "out")?;
        Ok(gpio)
    }

    fn set_value(&self, value: u8) -> io::Result<()> {
        let mut file = File::create(&self.value_path)?;
        write!(file, "{}", value)?;
        Ok(())
    }
}

fn main() -> io::Result<()> {
    // Define GPIO pins with your specific numbers
    let reset_pin_num = 51;  // P9_16 (1.19)
    let cs_pin_num = 5;      // P9_17 (0.05)
    
    // Initialize GPIO pins (also sets direction to output)
    let reset_pin = Gpio::new(reset_pin_num)?;
    let cs_pin = Gpio::new(cs_pin_num)?;
    
    // Open the binary file
    let mut file = File::open("/home/debian/ws2812b.bin")?;
    
    // Open SPI device
    let mut spi = Spidev::open("/dev/spidev0.0")?;
    
    // Configure SPI
    let options = SpidevOptions::new()
        .bits_per_word(8)
        .max_speed_hz(1_000_000)
        .mode(SpiModeFlags::SPI_MODE_0)
        .build();
    spi.configure(&options)?;
    
    // Reset sequence per your specifications
    println!("Starting reset sequence...");
    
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
    println!("Writing file data to SPI...");
    // Read and write in chunks
    let mut buffer = [0; 4096]; // 4KB chunks
    let mut total_bytes = 0;
    loop {
        let bytes_read = file.read(&mut buffer)?;
        if bytes_read == 0 {
            // Reached end of file
            break;
        }
        
        // Write this chunk to SPI
        spi.write(&buffer[0..bytes_read])?;
        
        total_bytes += bytes_read;
        println!("Wrote {} bytes so far", total_bytes);
    }
    println!("Ezt most ide irtam");
    // Write 100 dummy bytes (all zeros) to SPI
    println!("Writing dummy bytes...");
    let dummy_bytes = vec![0u8; 20];
    spi.write(&dummy_bytes)?;
    
    println!("SPI transfer complete: {} bytes written, plus 100 dummy bytes", total_bytes);

    println!("Setting CS to 1...");
    // Set CS to 1
    cs_pin.set_value(1)?;  // Release CS (high)

    println!("Waiting for 10 seconds...");
    thread::sleep(Duration::from_secs(10));
    
    println!("CS 0");
    cs_pin.set_value(0)?;

    let led_on = [0x01, 0x01];
    let led_off = [0x01, 0x00];
    let zero = [0x00];
    let one = [0x01];
    loop {
        println!("LED OFF");
        spi.write(&zero)?;

        thread::sleep(Duration::from_secs(5));
        println!("LED ON");
        spi.write(&zero)?;
        thread::sleep(Duration::from_secs(5));
    }
    Ok(())
}