/* ===================================================== */
/* SHT3X =============================================== */

#[derive(Clone, Copy)]
pub enum Sht3xAddress {
    High = 0x45,
    Low = 0x44,
}

const SHT3X_NUM_BYTE_READ: usize = 6;

/* ===================================================== */
/* COMMAND ============================================= */
pub enum Command {
    SoftReset,
    MeasureMediumCS,
}

impl Command {
    pub async fn send_to<I: embedded_hal_async::i2c::I2c>(self, sensor: &mut Sht3x<I>) {
        let write_buffer: [u8; 2] = match self {
            Command::SoftReset => [0x30, 0xA2],
            Command::MeasureMediumCS => [0x2C, 0x0D],
        };

        sensor
            .i2c_bus
            .write(sensor.address, &write_buffer)
            .await
            .expect("[error] sensor request measure.");
    }
}

/* ===================================================== */
/* STRUCT ============================================== */
pub struct Sht3x<I>
where
    I: embedded_hal_async::i2c::I2c,
{
    i2c_bus: I,
    address: u8,
    temperature: f32,
    humidity: f32,
}

impl<I> Sht3x<I>
where
    I: embedded_hal_async::i2c::I2c,
{
    pub async fn new(i2c_bus: I, address: Sht3xAddress) -> Self {
        let mut sensor = Self {
            i2c_bus,
            address: address as u8,
            temperature: 0.0_f32,
            humidity: 0.0_f32,
        };
        Command::SoftReset.send_to(&mut sensor).await;
        sensor
    }

    pub async fn read(&mut self) {
        Command::MeasureMediumCS.send_to(self).await;

        embassy_time::Timer::after_millis(10).await;
        let mut read_buffer = [0u8; SHT3X_NUM_BYTE_READ];

        self.i2c_bus
            .read(self.address, &mut read_buffer)
            .await
            .expect("[error] sensor read");

        self.process_raw_data(read_buffer)
    }

    fn process_raw_data(&mut self, raw_data: [u8; 6]) {
        let raw_temp = ((raw_data[0] as u16) << 8) | raw_data[1] as u16;
        let raw_hmid = ((raw_data[3] as u16) << 8) | raw_data[4] as u16;

        self.temperature = (175.0 * raw_temp as f32 / 65535.0) - 45.0;
        self.humidity = 100.0 * raw_hmid as f32 / 65535.0;
    }
}
