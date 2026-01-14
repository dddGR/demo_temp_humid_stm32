#![no_main]
#![no_std]
// For when developing
#![allow(dead_code)]
#![allow(unused_variables)]
#![allow(unused_imports)]

use rotating_cube as _;

use defmt::*;
use embassy_executor::{Spawner, main};
use embassy_stm32::{bind_interrupts, gpio, i2c, peripherals};
use embassy_time::Timer;

/* ===================================================== */
/* ===================================================== */

bind_interrupts!(struct Irqs {
    I2C1_EV => i2c::EventInterruptHandler<peripherals::I2C1>;
    I2C1_ER => i2c::ErrorInterruptHandler<peripherals::I2C1>;
});

/* ===================================================== */
/* ===================================================== */
#[main]
async fn main(_spawner: Spawner) {
    let perp = embassy_stm32::init(Default::default());
    info!("STM32 started...");

    let mut led = gpio::Output::new(perp.PC13, gpio::Level::High, gpio::Speed::Low);
    let button = gpio::Input::new(perp.PA0, gpio::Pull::Up);

    // embassy_stm32::pac::AFIO
    //     .mapr()
    //     .modify(|w| w.set_i2c1_remap(true));

    let i2c1 = i2c::I2c::new(
        perp.I2C1,
        perp.PB6,
        perp.PB7,
        Irqs,
        perp.DMA1_CH6,
        perp.DMA1_CH7,
        i2c::Config::default(),
    );

    // sensor_init(&mut i2c1).await;
    // let mut sensor = Sht3x::new(i2c1, Sht3xAddress::Low).await;

    let mut display = Ssd1306::new(i2c1, Ssd1306Address::High).await;

    const SPIRTE_W: u8 = 128;
    const SPIRTE_H: u8 = 33;

    let sprt1 = Sprite::new(SPIRTE_W, SPIRTE_H, 0, 4);
    sprt1.fill_with(&mut display, Color1Bit::White);
    sprt1.push_to(&mut display).await;

    const SPIRTE_W2: u8 = 20;
    const SPIRTE_H2: u8 = 20;

    let sprt2 = Sprite::new(SPIRTE_W2, SPIRTE_H2, 4, 12);
    sprt2.fill_with(&mut display, Color1Bit::Black);

    sprt2.push_to(&mut display).await;

    loop {
        // if button.is_low() {
        //     led.set_low();
        //     sensor.read().await;
        //     info!(
        //         "SHT3x read: temp {=f32}, humid {=f32}",
        //         sensor.temperature, sensor.humidity
        //     );

        //     Timer::after_millis(1000).await;
        // }
        // led.set_high();
        led.toggle();
        Timer::after_millis(200).await;
    }
}

/* ===================================================== */
/* SHT3X =============================================== */
/* ===================================================== */
/* COMMAND ============================================= */
struct Sht3xCMD;

impl Sht3xCMD {
    fn soft_reset(self) -> [u8; 2] {
        [0x30, 0xA2]
    }
    fn measure_medium_cs(self) -> [u8; 2] {
        [0x2C, 0x0D]
    }
    fn blank_read_buffer(self) -> [u8; 6] {
        [0; 6]
    }
}

#[derive(Clone, Copy)]
enum Sht3xAddress {
    High = 0x45,
    Low = 0x44,
}

/* ===================================================== */
/* STRUCT ============================================== */
struct Sht3x<I>
where
    I: embedded_hal_async::i2c::I2c,
{
    i2c_bus: I,
    address: Sht3xAddress,
    temperature: f32,
    humidity: f32,
}

impl<I> Sht3x<I>
where
    I: embedded_hal_async::i2c::I2c,
{
    async fn new(i2c_bus: I, address: Sht3xAddress) -> Self {
        let mut ss = Self {
            i2c_bus,
            address,
            temperature: 0.0_f32,
            humidity: 0.0_f32,
        };
        ss._init().await;
        ss
    }

    async fn _init(&mut self) {
        let write_buffer = Sht3xCMD.soft_reset();
        self.i2c_bus
            .write(self.address as u8, &write_buffer)
            .await
            .expect("[error] I2c write init.");
    }

    async fn read(&mut self) {
        let write_buffer = Sht3xCMD.measure_medium_cs();
        self.i2c_bus
            .write(self.address as u8, &write_buffer)
            .await
            .expect("[error] sensor request measure.");

        Timer::after_millis(10).await;
        let mut read_buffer = Sht3xCMD.blank_read_buffer();

        self.i2c_bus
            .read(self.address as u8, &mut read_buffer)
            .await
            .expect("[error] sensor read");

        self._process_raw_data(read_buffer)
    }

    fn _process_raw_data(&mut self, raw_data: [u8; 6]) {
        let raw_temp = ((raw_data[0] as u16) << 8) | raw_data[1] as u16;
        let raw_hmid = ((raw_data[3] as u16) << 8) | raw_data[4] as u16;

        self.temperature = (175.0 * raw_temp as f32 / 65535.0) - 45.0;
        self.humidity = 100.0 * raw_hmid as f32 / 65535.0;
    }
}

/* ===================================================== */
/* SSD1306 OLED ======================================== */
/* ===================================================== */
/* PARAMS ============================================== */
const SSD1306_WIDTH: usize = 128;
const SSD1306_HEIGHT: usize = 64;

#[derive(Clone, Copy)]
enum Ssd1306Address {
    High = 0x3C,
    Low = 0x3D,
}

const SSD1306_BUFFER_SIZE: usize = SSD1306_WIDTH * (SSD1306_HEIGHT / 8);

const SSD1306_CMD_BYTE: u8 = 0x00;
const SSD1306_DATA_BYTE: u8 = 0x40;

/// index of page max
const SSD1306_MAX_PAGE: u8 = ((SSD1306_HEIGHT - 1) / 8) as u8;
/// index of column max
const SSD1306_MAX_COL: u8 = (SSD1306_WIDTH - 1) as u8;

/* ===================================================== */
/* COMMAND ============================================= */
enum CommandSet {
    Multiplex(u8),
    StartLine(u8),
    DisplayOffset(u8),
    SegmentRemap(bool),
    ComScanDirection(u8),
    ComPin(u8),
    Contrast(u8),
    EntireDisplayON(bool),
    DisplayClockDiv(u8),
    ChargePump(u8),
    DisplayON(bool),
    DisplayInvert(bool),
    MemoryMode(Ssd1306MemoryMode),
    PageAddress(u8, u8),
    ColumnAddress(u8, u8),
}

macro_rules! set_values {
    ($x:expr) => {
        (1, $x as u8, 0, 0)
    };
    ($x:expr, $y:expr) => {
        (2, $x as u8, $y as u8, 0)
    };
    ($x:expr, $y:expr, $z:expr) => {
        (3, $x as u8, $y as u8, $z as u8)
    };
}

impl CommandSet {
    async fn send_to<I2c>(self, screen: &mut Ssd1306<I2c>)
    where
        I2c: embedded_hal_async::i2c::I2c,
    {
        let buff_len;
        // [0]=0x00 already command byte for ssd1306,
        // the rest 3 bytes is map to command to send out.
        let mut buff = [0u8; 4];
        (buff_len, buff[1], buff[2], buff[3]) = match self {
            CommandSet::Multiplex(x) => set_values!(0xA8, x),
            CommandSet::StartLine(x) => set_values!(x),
            CommandSet::DisplayOffset(x) => set_values!(0xD3, x),
            CommandSet::SegmentRemap(x) => set_values!(0xA0 | x as u8),
            CommandSet::ComScanDirection(x) => set_values!(x),
            CommandSet::ComPin(x) => set_values!(0xDA, x),
            CommandSet::Contrast(x) => set_values!(0x81, x),
            CommandSet::EntireDisplayON(on) => set_values!(0xA4 | on as u8),
            CommandSet::DisplayClockDiv(x) => set_values!(0xD5, x),
            CommandSet::ChargePump(x) => set_values!(0x8D, x),
            CommandSet::DisplayON(on) => set_values!(0xAE | on as u8),
            CommandSet::DisplayInvert(on) => set_values!(0xA6 | on as u8),
            CommandSet::MemoryMode(x) => set_values!(0x20, x),
            CommandSet::PageAddress(min, max) => set_values!(0x22, min, max),
            CommandSet::ColumnAddress(min, max) => set_values!(0x21, min, max),
        };
        screen
            .i2c_bus
            .write(screen.address, &buff[..=buff_len])
            .await
            .expect("[error] -- send cmd via i2c");
    }
}

enum Ssd1306MemoryMode {
    PageAddress = 0x10,
    Horizontal = 0x00,
    Vertical = 0x01,
}

#[derive(Clone, Copy)]
enum Color1Bit {
    Black,
    White,
}

/* ===================================================== */
/* STRUCT ============================================== */
struct Ssd1306<I>
where
    I: embedded_hal_async::i2c::I2c,
{
    i2c_bus: I,
    address: u8,
    buffer: [u8; SSD1306_BUFFER_SIZE],
}

impl<I> Ssd1306<I>
where
    I: embedded_hal_async::i2c::I2c,
{
    async fn new(i2c_bus: I, address: Ssd1306Address) -> Self {
        let buffer = [0u8; SSD1306_BUFFER_SIZE];
        let mut display = Self {
            i2c_bus,
            address: address as u8,
            buffer,
        };
        display._init().await;
        display.clear_screen(true).await;
        display
    }

    async fn _init(&mut self) {
        /* Init sequent */
        CommandSet::DisplayON(false).send_to(self).await;
        CommandSet::Multiplex(0x3F).send_to(self).await;
        CommandSet::DisplayOffset(0x00).send_to(self).await;
        CommandSet::StartLine(0x40).send_to(self).await;
        CommandSet::SegmentRemap(true).send_to(self).await;
        CommandSet::ComScanDirection(0xC8).send_to(self).await;
        CommandSet::ComPin(0x12).send_to(self).await;
        CommandSet::Contrast(0x7F).send_to(self).await;
        CommandSet::EntireDisplayON(false).send_to(self).await;
        CommandSet::DisplayInvert(false).send_to(self).await;
        CommandSet::DisplayClockDiv(0x80).send_to(self).await;
        CommandSet::ChargePump(0x14).send_to(self).await;
        CommandSet::DisplayON(true).send_to(self).await;

        // Set memory mode, this mode is fix during runtime
        CommandSet::MemoryMode(Ssd1306MemoryMode::Horizontal)
            .send_to(self)
            .await;
    }

    /// Clear entire screen
    async fn clear_screen(&mut self, update: bool) {
        self.buffer.fill(0x00);

        if update {
            self.update().await;
        }
    }

    async fn update(&mut self) {
        // reset cursor to (0, 0)
        CommandSet::PageAddress(0x00, SSD1306_MAX_PAGE)
            .send_to(self)
            .await;
        CommandSet::ColumnAddress(0x00, SSD1306_MAX_COL)
            .send_to(self)
            .await;

        for page in self.buffer.chunks(SSD1306_WIDTH) {
            let mut temp_buff = [SSD1306_DATA_BYTE; SSD1306_WIDTH + 1];
            temp_buff[1..(page.len() + 1)].copy_from_slice(page);
            self.i2c_bus
                .write(self.address, &temp_buff)
                .await
                .expect("[failed] -- write to screen");
        }
    }

    async fn push(&mut self, buffer: &[u8], page: u8, col: u8) {
        // set cursor
        CommandSet::PageAddress(page, SSD1306_MAX_PAGE)
            .send_to(self)
            .await;
        CommandSet::ColumnAddress(col, SSD1306_MAX_COL)
            .send_to(self)
            .await;

        self.i2c_bus
            .write(self.address, buffer)
            .await
            .expect("[failed] -- write to screen");
    }

    /// draw single point to the screen buffer
    fn draw_point(&mut self, x: u8, y: u8, color: Color1Bit) {
        //
        if x > SSD1306_WIDTH as u8 || y > SSD1306_HEIGHT as u8 {
            return;
        }

        let page = ((y + 8) / 8) - 1; // avoid under flow
        let index = page as usize * SSD1306_WIDTH + x as usize;
        let bit = 1 << (y - (page * 8));

        match color {
            Color1Bit::Black => self.buffer[index] &= !bit,
            Color1Bit::White => self.buffer[index] |= bit,
        }
    }
}

struct Sprite {
    width: u8,
    height: u8,
    x_offset: u8,
    y_offset: u8,
}

impl Sprite {
    fn new(width: u8, height: u8, x_offset: u8, y_offset: u8) -> Self {
        Self {
            width,
            height,
            x_offset,
            y_offset,
        }
    }

    /// get the index of the screen page that contain the sprite
    fn get_page_index_range(&self) -> (u8, u8) {
        (
            ((self.y_offset + 8) / 8) - 1,
            (self.y_offset + self.height + 8) / 8,
        )
    }

    /// push the frame buffer correspond to sprite to the display
    async fn push_to<I>(&self, screen: &mut Ssd1306<I>)
    where
        I: embedded_hal_async::i2c::I2c,
    {
        // send the part of the screen buffer contain the
        // sprite to the screen
        let mut write_buff = [SSD1306_DATA_BYTE; SSD1306_WIDTH + 1];

        let (page_start, page_end) = self.get_page_index_range();

        // iterate over all the pages
        for page in page_start..page_end {
            let index = page as usize * SSD1306_WIDTH + self.x_offset as usize;

            // get the value from screen buffer to temp buffer
            write_buff[1..=self.width as usize]
                .copy_from_slice(&screen.buffer[index..(index + self.width as usize)]);

            // push temp buffer to the screen
            screen
                .push(&write_buff[..=self.width as usize], page, self.x_offset)
                .await;
        }
    }

    fn fill_with<I>(&self, screen: &mut Ssd1306<I>, color: Color1Bit)
    where
        I: embedded_hal_async::i2c::I2c,
    {
        for i in 0..self.width {
            for j in 0..self.height {
                self.draw_point_to(screen, i, j, color);
            }
        }
    }

    /// wrapper to map point from sprite to the screen buffer
    fn draw_point_to<I>(&self, screen: &mut Ssd1306<I>, x: u8, y: u8, color: Color1Bit)
    where
        I: embedded_hal_async::i2c::I2c,
    {
        if x >= self.width || y >= self.height {
            return;
        }
        // convert x-y coord to coord on screen buffer
        let x_pos = x + self.x_offset;
        let y_pox = y + self.y_offset;
        // write to screen buffer
        screen.draw_point(x_pos, y_pox, color);
    }
}
