use clap::{Parser, ValueEnum};
use spidev::SpiModeFlags;
use gpio_cdev::{LineRequestFlags, EventRequestFlags};

#[derive(Debug, Clone, Copy, ValueEnum, Parser)]
pub enum SpiMode {
    Mode0,
    Mode1,
    Mode2,
    Mode3,
}

impl From<SpiMode> for SpiModeFlags {
    fn from(mode: SpiMode) -> Self {
        match mode {
            SpiMode::Mode0 => SpiModeFlags::SPI_MODE_0,
            SpiMode::Mode1 => SpiModeFlags::SPI_MODE_1,
            SpiMode::Mode2 => SpiModeFlags::SPI_MODE_2,
            SpiMode::Mode3 => SpiModeFlags::SPI_MODE_3,
        }
    }
}

#[derive(Debug, Clone, Copy, Parser)]
pub struct SpiConfig {
    pub speed_hz: u32,
    pub mode: SpiMode,
    pub bits_per_word: u8,
    pub msb_first: bool,
}

pub struct GpioConfig<'a> {
    pub line: u32,
    pub chip: &'a str,
    pub direction: LineRequestFlags,
    pub event_request_flags: Option<EventRequestFlags>,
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
    pub reset_gpio: GpioConfig<'a>,
    pub cs_gpio: GpioConfig<'a>,
    pub board: Board,
}
