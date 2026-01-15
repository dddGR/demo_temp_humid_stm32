#![no_main]
#![no_std]
// For when developing
// #![allow(dead_code)]
// #![allow(unused_variables)]
// #![allow(unused_imports)]

use heapless::String;
use temp_humid as _;
use temp_humid::sht3x_blocking::{Sht3x, Sht3xAddress};
use temp_humid::ssd1306::{Color1Bit, Sprite, Ssd1306, Ssd1306Address};

use defmt::*;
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
#[embassy_executor::main]
async fn main(_spawner: embassy_executor::Spawner) {
    let perp = embassy_stm32::init(Default::default());
    info!("STM32 started...");

    let mut led = gpio::Output::new(perp.PC13, gpio::Level::High, gpio::Speed::Low);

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

    let i2c2 = i2c::I2c::new_blocking(perp.I2C2, perp.PB10, perp.PB11, i2c::Config::default());

    let mut sensor = Sht3x::new(i2c2, Sht3xAddress::Low);
    let mut display = Ssd1306::new(i2c1, Ssd1306Address::High).await;

    const SPIRTE_W: u8 = 128;
    const SPIRTE_H: u8 = 32;

    let sprt1 = Sprite::new(SPIRTE_W, SPIRTE_H, 0, 0);
    sprt1.fill_with(&mut display, Color1Bit::Black);
    sprt1.draw_str_to(&mut display, 12, 8, Color1Bit::White, "I'm invincible");
    sprt1.push_to(&mut display).await;

    loop {
        led.set_low();
        sensor.read().await;

        sprt1.fill_with(&mut display, Color1Bit::Black);
        {
            let info: String<22> = heapless::format!("Temperature: {:.3} C", sensor.temperature)
                .expect("[error] -- write string 1");
            sprt1.draw_str_to(&mut display, 4, 4, Color1Bit::White, &info);
        }

        {
            let info: String<22> = heapless::format!("Humidity: {:.3} %", sensor.humidity)
                .expect("[error] -- write string 2");
            sprt1.draw_str_to(&mut display, 4, 16, Color1Bit::White, &info);
        }

        sprt1.push_to(&mut display).await;

        // info!(
        //     "Value read: C={}, H={}",
        //     sensor.temperature, sensor.humidity
        // );

        Timer::after_millis(200).await;
        led.set_high();
        Timer::after_millis(300).await;
    }
}
