#![allow(clippy::await_holding_refcell_ref)]

use core::cell::RefCell;
use embedded_hal_async::i2c::I2c;

/* ===================================================== */
/* PARAMS ============================================== */
pub const SSD1306_WIDTH: usize = 128;
pub const SSD1306_HEIGHT: usize = 64;

pub const SSD1306_BUFFER_SIZE: usize = SSD1306_WIDTH * (SSD1306_HEIGHT / 8);

pub const SSD1306_CMD_BYTE: u8 = 0x00;
pub const SSD1306_DATA_BYTE: u8 = 0x40;

/// index of page max
pub const SSD1306_MAX_PAGE: u8 = ((SSD1306_HEIGHT - 1) / 8) as u8;
/// index of column max
pub const SSD1306_MAX_COL: u8 = (SSD1306_WIDTH - 1) as u8;

#[derive(Clone, Copy)]
pub enum Ssd1306Address {
    High = 0x3C,
    Low = 0x3D,
}

pub enum Ssd1306MemoryMode {
    PageAddress = 0x10,
    Horizontal = 0x00,
    Vertical = 0x01,
}

#[derive(Clone, Copy)]
pub enum Color1Bit {
    Black,
    White,
}

impl Color1Bit {
    fn from_u8(value: u8, flip: bool) -> Self {
        if (value ^ flip as u8) != 0 {
            Color1Bit::White
        } else {
            Color1Bit::Black
        }
    }
}

/* ===================================================== */
/* COMMAND ============================================= */
pub enum CommandSet {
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
    pub async fn send_to<I: I2c>(self, dev: &mut Ssd1306<'_, I>) {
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

        let mut i2c = dev.i2c.borrow_mut();
        i2c.write(dev.address, &buff[..=buff_len])
            .await
            .expect("[error] -- send cmd via i2c");
    }
}

/* ===================================================== */
/* MAIN STRUCT ========================================= */
pub struct Ssd1306<'a, I: I2c> {
    pub i2c: &'a RefCell<I>,
    pub address: u8,
    buffer: [u8; SSD1306_BUFFER_SIZE],
}

impl<'a, I: I2c> Ssd1306<'a, I> {
    pub async fn new(i2c_bus: &'a RefCell<I>, address: Ssd1306Address) -> Self {
        let buffer = [0u8; SSD1306_BUFFER_SIZE];
        let mut display = Self {
            i2c: i2c_bus,
            address: address as u8,
            buffer,
        };
        display.init().await;
        display.clear_screen(true).await;
        display
    }

    async fn init(&mut self) {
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
    pub async fn clear_screen(&mut self, update: bool) {
        self.buffer.fill(0x00);

        if update {
            self.update().await;
        }
    }

    pub async fn update(&mut self) {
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

            let mut i2c = self.i2c.borrow_mut();
            i2c.write(self.address, &temp_buff)
                .await
                .expect("[failed] -- write to screen");
        }
    }

    pub async fn push(&mut self, buffer: &[u8], page: u8, col: u8) {
        // set cursor
        CommandSet::PageAddress(page, SSD1306_MAX_PAGE)
            .send_to(self)
            .await;
        CommandSet::ColumnAddress(col, SSD1306_MAX_COL)
            .send_to(self)
            .await;

        let mut i2c = self.i2c.borrow_mut();
        i2c.write(self.address, buffer)
            .await
            .expect("[failed] -- write to screen");
    }

    /// draw single point to the screen buffer
    pub fn draw_point(&mut self, x: u8, y: u8, color: Color1Bit) {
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

/* ===================================================== */
/* SPRITE ============================================== */
pub struct Sprite {
    pub width: u8,
    pub height: u8,
    pub x_offset: u8,
    pub y_offset: u8,
}

impl Sprite {
    pub fn new(width: u8, height: u8, x_offset: u8, y_offset: u8) -> Self {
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
            (self.y_offset + self.height).div_ceil(8),
        )
    }

    /// push the frame buffer correspond to sprite to the display
    pub async fn push_to<I: I2c>(&self, screen: &mut Ssd1306<'_, I>) {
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

    pub fn fill_with<I: I2c>(&self, screen: &mut Ssd1306<I>, color: Color1Bit) {
        for i in 0..self.width {
            for j in 0..self.height {
                self.draw_point_to(screen, i, j, color);
            }
        }
    }

    /// wrapper to map point from sprite to the screen buffer
    pub fn draw_point_to<I: I2c>(&self, screen: &mut Ssd1306<I>, x: u8, y: u8, color: Color1Bit) {
        if x >= self.width || y >= self.height {
            return;
        }
        // convert x-y coord to coord on screen buffer
        let x_pos = x + self.x_offset;
        let y_pox = y + self.y_offset;
        // write to screen buffer
        screen.draw_point(x_pos, y_pox, color);
    }

    pub fn draw_char_to<I: I2c>(
        &self,
        screen: &mut Ssd1306<I>,
        x: u8,
        y: u8,
        color: Color1Bit,
        cha: &char,
    ) {
        let index = (*cha as usize - 32) * FONT_TEXT_WIDE;
        for (x_shift, bitmap) in FONT_LUT[index..index + FONT_TEXT_WIDE].iter().enumerate() {
            for (y_shift, bit) in (0..FONT_TEXT_HEIGHT).map(|i| bitmap >> i & 0x1).enumerate() {
                let color = match color {
                    Color1Bit::Black => Color1Bit::from_u8(bit, true),
                    Color1Bit::White => Color1Bit::from_u8(bit, false),
                };

                self.draw_point_to(screen, x + x_shift as u8, y + y_shift as u8, color);
            }
        }
    }

    pub fn draw_str_to<I: I2c>(
        &self,
        screen: &mut Ssd1306<I>,
        x: u8,
        y: u8,
        color: Color1Bit,
        string: &str,
    ) {
        for (offset, cha) in string.chars().enumerate() {
            self.draw_char_to(screen, x + (offset * FONT_TEXT_WIDE) as u8, y, color, &cha);
        }
    }
}

/* ===================================================== */
/* 5x7 OLED FONT ======================================= */

const FONT_TEXT_WIDE: usize = 5;
const FONT_TEXT_HEIGHT: usize = 7;

const FONT_LUT: [u8; 470] = [
    0x00, 0x00, 0x00, 0x00, 0x00, // (space)
    0x00, 0x00, 0x5F, 0x00, 0x00, // !
    0x00, 0x07, 0x00, 0x07, 0x00, // "
    0x14, 0x7F, 0x14, 0x7F, 0x14, // #
    0x24, 0x2A, 0x7F, 0x2A, 0x12, // $
    0x23, 0x13, 0x08, 0x64, 0x62, // %
    0x36, 0x49, 0x55, 0x22, 0x50, // &
    0x00, 0x05, 0x03, 0x00, 0x00, // '
    0x00, 0x1C, 0x22, 0x41, 0x00, // (
    0x00, 0x41, 0x22, 0x1C, 0x00, // )
    0x08, 0x2A, 0x1C, 0x2A, 0x08, // *
    0x08, 0x08, 0x3E, 0x08, 0x08, // +
    0x00, 0x50, 0x30, 0x00, 0x00, // ,
    0x08, 0x08, 0x08, 0x08, 0x08, // -
    0x00, 0x60, 0x60, 0x00, 0x00, // .
    0x20, 0x10, 0x08, 0x04, 0x02, // /
    0x3E, 0x51, 0x49, 0x45, 0x3E, // 0
    0x00, 0x42, 0x7F, 0x40, 0x00, // 1
    0x42, 0x61, 0x51, 0x49, 0x46, // 2
    0x21, 0x41, 0x45, 0x4B, 0x31, // 3
    0x18, 0x14, 0x12, 0x7F, 0x10, // 4
    0x27, 0x45, 0x45, 0x45, 0x39, // 5
    0x3C, 0x4A, 0x49, 0x49, 0x30, // 6
    0x01, 0x71, 0x09, 0x05, 0x03, // 7
    0x36, 0x49, 0x49, 0x49, 0x36, // 8
    0x06, 0x49, 0x49, 0x29, 0x1E, // 9
    0x00, 0x36, 0x36, 0x00, 0x00, // :
    0x00, 0x56, 0x36, 0x00, 0x00, // ;
    0x00, 0x08, 0x14, 0x22, 0x41, // <
    0x14, 0x14, 0x14, 0x14, 0x14, // =
    0x41, 0x22, 0x14, 0x08, 0x00, // >
    0x02, 0x01, 0x51, 0x09, 0x06, // ?
    0x32, 0x49, 0x79, 0x41, 0x3E, // @
    0x7E, 0x11, 0x11, 0x11, 0x7E, // A
    0x7F, 0x49, 0x49, 0x49, 0x36, // B
    0x3E, 0x41, 0x41, 0x41, 0x22, // C
    0x7F, 0x41, 0x41, 0x22, 0x1C, // D
    0x7F, 0x49, 0x49, 0x49, 0x41, // E
    0x7F, 0x09, 0x09, 0x01, 0x01, // F
    0x3E, 0x41, 0x41, 0x51, 0x32, // G
    0x7F, 0x08, 0x08, 0x08, 0x7F, // H
    0x00, 0x41, 0x7F, 0x41, 0x00, // I
    0x20, 0x40, 0x41, 0x3F, 0x01, // J
    0x7F, 0x08, 0x14, 0x22, 0x41, // K
    0x7F, 0x40, 0x40, 0x40, 0x40, // L
    0x7F, 0x02, 0x04, 0x02, 0x7F, // M
    0x7F, 0x04, 0x08, 0x10, 0x7F, // N
    0x3E, 0x41, 0x41, 0x41, 0x3E, // O
    0x7F, 0x09, 0x09, 0x09, 0x06, // P
    0x3E, 0x41, 0x51, 0x21, 0x5E, // Q
    0x7F, 0x09, 0x19, 0x29, 0x46, // R
    0x46, 0x49, 0x49, 0x49, 0x31, // S
    0x01, 0x01, 0x7F, 0x01, 0x01, // T
    0x3F, 0x40, 0x40, 0x40, 0x3F, // U
    0x1F, 0x20, 0x40, 0x20, 0x1F, // V
    0x7F, 0x20, 0x18, 0x20, 0x7F, // W
    0x63, 0x14, 0x08, 0x14, 0x63, // X
    0x03, 0x04, 0x78, 0x04, 0x03, // Y
    0x61, 0x51, 0x49, 0x45, 0x43, // Z
    0x00, 0x00, 0x7F, 0x41, 0x41, // [
    0x02, 0x04, 0x08, 0x10, 0x20, // "\"
    0x41, 0x41, 0x7F, 0x00, 0x00, // ]
    0x04, 0x02, 0x01, 0x02, 0x04, // ^
    0x40, 0x40, 0x40, 0x40, 0x40, // _
    0x00, 0x01, 0x02, 0x04, 0x00, // `
    0x20, 0x54, 0x54, 0x54, 0x78, // a
    0x7F, 0x48, 0x44, 0x44, 0x38, // b
    0x38, 0x44, 0x44, 0x44, 0x20, // c
    0x38, 0x44, 0x44, 0x48, 0x7F, // d
    0x38, 0x54, 0x54, 0x54, 0x18, // e
    0x08, 0x7E, 0x09, 0x01, 0x02, // f
    0x08, 0x14, 0x54, 0x54, 0x3C, // g
    0x7F, 0x08, 0x04, 0x04, 0x78, // h
    0x00, 0x44, 0x7D, 0x40, 0x00, // i
    0x20, 0x40, 0x44, 0x3D, 0x00, // j
    0x00, 0x7F, 0x10, 0x28, 0x44, // k
    0x00, 0x41, 0x7F, 0x40, 0x00, // l
    0x7C, 0x04, 0x18, 0x04, 0x78, // m
    0x7C, 0x08, 0x04, 0x04, 0x78, // n
    0x38, 0x44, 0x44, 0x44, 0x38, // o
    0x7C, 0x14, 0x14, 0x14, 0x08, // p
    0x08, 0x14, 0x14, 0x18, 0x7C, // q
    0x7C, 0x08, 0x04, 0x04, 0x08, // r
    0x48, 0x54, 0x54, 0x54, 0x20, // s
    0x04, 0x3F, 0x44, 0x40, 0x20, // t
    0x3C, 0x40, 0x40, 0x20, 0x7C, // u
    0x1C, 0x20, 0x40, 0x20, 0x1C, // v
    0x3C, 0x40, 0x30, 0x40, 0x3C, // w
    0x44, 0x28, 0x10, 0x28, 0x44, // x
    0x0C, 0x50, 0x50, 0x50, 0x3C, // y
    0x44, 0x64, 0x54, 0x4C, 0x44, // z
    0x00, 0x08, 0x36, 0x41, 0x00, // {
    0x00, 0x00, 0x7F, 0x00, 0x00, // |
    0x00, 0x41, 0x36, 0x08, 0x00, // }
];
