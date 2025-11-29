use clap::ValueEnum;
use spidev::SpiModeFlags;
use gpio_cdev::{LineRequestFlags, EventRequestFlags};
use std::path::PathBuf;
use std::fmt;

#[derive(Debug, Clone, Copy, ValueEnum)]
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

/// Helper struct for passing SPI config to your library functions
#[derive(Debug, Clone)]
pub struct SpiConfig {
    pub device: String,
    pub speed_hz: u32,
    pub mode: SpiMode,
    pub bits_per_word: u8,
    pub msb_first: bool,
}

/// Helper struct for passing GPIO config
// REMOVED: #[derive(Debug, Clone)] because EventRequestFlags does not implement them
pub struct GpioConfig {
    pub line: u32,
    pub chip: String,
    pub direction: LineRequestFlags,
    pub event_request_flags: Option<EventRequestFlags>,
}

// Manual Debug implementation that skips the non-Debug flags
impl fmt::Debug for GpioConfig {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("GpioConfig")
            .field("line", &self.line)
            .field("chip", &self.chip)
            // We assume LineRequestFlags works, if not, remove this line too
            .field("direction", &self.direction)
            .field("event_request_flags", &"Option<EventRequestFlags>") // Placeholder
            .finish()
    }
}

#[derive(Debug, Clone, Copy, ValueEnum)]
pub enum Board {
    Icebreaker,
    XilinxSpartan,
}

// REMOVED: #[derive(Debug, Clone)] because it contains GpioConfig
pub struct ProgramOptions {
    pub binary_path: PathBuf,
    pub spi_config: SpiConfig,
    pub reset_gpio: GpioConfig,
    pub cs_gpio: GpioConfig,
    pub board: Board,
}

// Manual Debug to support GpioConfig's manual implementation
impl fmt::Debug for ProgramOptions {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ProgramOptions")
            .field("binary_path", &self.binary_path)
            .field("spi_config", &self.spi_config)
            .field("reset_gpio", &self.reset_gpio)
            .field("cs_gpio", &self.cs_gpio)
            .field("board", &self.board)
            .finish()
    }
}
