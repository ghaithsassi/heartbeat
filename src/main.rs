#![no_std]
#![no_main]

use esp32 as _;
use esp_hal::{
    adc::{self, periphes},
    clock::{Clock, XtalAsRc},
    delay::Delay,
    gpio::{Input, Io, InputLevel, Pull},
    main,
    uart,
};

mod ecg;
mod protocol;

use ecg::Pipeline;
use protocol::{fmt, Msg};

/// AD8232 ECG output (OUT pin) -> GPIO32 (ESP32 ADC1_CH1).
/// AD8232 heartbeat pulse (HLIP pin) -> GPIO25 (optional, pull-down).
/// AD8232 lead-off detect (DRLB pin, active-low) -> GPIO26 (optional, pull-up).
const SAMPLE_RATE_HZ: u32 = 256;

fn write_line(uart: &mut uart::Uart<esp32::Peripherals>, msg: &Msg) {
    let mut line = [b'0'; 32];
    let n = fmt(msg, &mut line);
    if n > 0 {
        uart.write(&line[..n]).ok();
        uart.flush().ok();
    }
}

#[main]
fn main() -> ! {
    let system = esp32::System::take();
    let peripherals = esp32::Peripherals::take();

    // 80 MHz XTAL clock (ESP32 classic)
    let clocks = Clock::xtral()
        .ok()
        .and_then(|c| c.with_80m().freeze(&system))
        .unwrap();

    let mut delay = Delay::new();

    // UART0 (USB-UART bridge pins) at 115200
    let mut uart0 =
        uart::Uart::new(peripherals.UART0, uart::Config::default().baud(115200), &clocks);

    // GPIO: HLIP (beat pulse) + DRLB (lead-off detect)
    let io = Io::new(peripherals.GPIO);
    let hlip = Input::new(&mut io.GPIO25, InputLevel::Low, Pull::Down); // HLIP pulse
    let drlb = Input::new(&mut io.GPIO26, InputLevel::High, Pull::Up); // DRLB active-low

    write_line(
        &mut uart0,
        &Msg::Text("# heartbeat-esp32 AD8232 @256Hz | S=<mV> B=<bpm>,<ib> L=<leadoff>"),
    );
    let lead_off = !drlb.is_high();
    write_line(&mut uart0, &Msg::Lead(lead_off));

    // ADC1 channel 1 (GPIO32), ~12-bit, returns millivolts
    let mut adc1 = periphes::Adc1::new(peripherals.ADC1, &adc::AdcConfig::default());
    let mut ch = adc1.channel_1;
    ch.enable();

    let period_us = (1_000_000u32 / SAMPLE_RATE_HZ) as u64;

    let mut pipeline = Pipeline::new();
    let mut hlip_prev = hlip.is_high();
    let mut lead_off = !drlb.is_high();
    let mut sample_n: u64 = 0;

    loop {
        let now_ms = (sample_n * (4_000u64 / SAMPLE_RATE_HZ)) as u32;

        // 1) AD8232 hardware beat pulse (HLIP rising edge)
        let hlip_now = hlip.is_high();
        if hlip_now && !hlip_prev {
            if let Some(b) = pipeline.external_beat(now_ms) {
                write_line(&mut uart0, &Msg::Beat(&b));
            }
        }
        hlip_prev = hlip_now;

        // 2) firmware R-wave detector on the filtered signal
        let raw: f32 = ch.read().unwrap();
        let (ecg_mv, beat) = pipeline.process(raw, now_ms);
        if let Some(b) = beat {
            write_line(&mut uart0, &Msg::Beat(&b));
        }

        // 3) stream the (filtered) sample
        write_line(&mut uart0, &Msg::Sample(ecg_mv));

        // 4) lead-off state change? (DRLB is active-low)
        let off = !drlb.is_high();
        if off != lead_off {
            lead_off = off;
            write_line(&mut uart0, &Msg::Lead(off));
        }

        sample_n += 1;

        delay.delay_us(period_us);
    }
}
