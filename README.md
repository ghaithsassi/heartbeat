# heartbeat — AD8232 ECG on bare-metal ESP32-Rust

AD8232 heart-rate front-end wired to an ESP32-WROOM-32. The firmware
(bare-metal Rust, esp-hal, no RTOS/no Arduino) samples the AD8232 analog
output at 256 Hz, applies a low-pass + baseline-wander filter, detects R
waves (firmware and/or the AD8232's own HLIP pulse), and streams everything
over UART at 115200. A Python or browser monitor renders the live ECG trace
and BPM.

## Wiring

| AD8232 breakout | ESP32-WROOM-32 | notes |
|---|---|---|
| VDD | 3V3 | also GND to GND (shared ground!) |
| GND | GND | connect both boards |
| OUT | GPIO32 | ADC1_CH1 |
| HLIP | GPIO25 | heartbeat pulse, optional (pulled down in FW) |
| DRLB | GPIO26 | lead-off detect, optional active-low (pulled up in FW) |
| RA | electrode (e.g. left wrist) | + gel / wet sponge |
| SA (ground) | right wrist / other electrode | |
| RL | common ground electrode (chest/belt) | |

> HLIP and DRLB are optional: if not wired, the firmware R-wave detector
> still gives BPM, and lead-off simply never reports.

## Serial protocol (115200, 8N1, one state per line)

```
# <header comment>          sent once at startup
S,-127.34\r\n               filtered ECG sample in mV, 256 Hz
B,72,833\r\n                beat: bpm, inter-beat interval in ms
L,1\r\n                     lead state, 1 = lead-off (only on change)
```

## Monitors (pick one)

- **Browser (no install):** open `web/monitor.html` in Chrome/Edge, click
  Connect, pick the serial port.
- **Python:**
  ```bash
  pip install pyserial matplotlib
  python tools/monitor.py --port /dev/ttyUSB0   # or COM5 on Windows
  ```

## Firmware structure

```
src/main.rs       peripherals, UART, GPIO, main 256 Hz loop
src/ecg.rs        LPF -> baseline removal -> R-wave detect -> BPM
src/protocol.rs   line protocol framing
```

Tunables: `SAMPLE_RATE_HZ` (main.rs), `R_THRESHOLD_MV` / `REFRACTORY_MS` /
filter constants (ecg.rs).

## Build (later step)

Target `esp32` (baremetal, Xtensa). Toolchain pieces that will be needed:

- rustup target: `rustup target add esp32`
- Xtensa LLVM toolchain (`xtensa-esp32-elf-gcc` provides `ld`/`objcopy`
  referenced by the esp-hal link flags)
- `cargo build --release`

Details TBD — this scaffold is code-only for now.

## Troubleshooting

- No trace / flat line: check shared GND, VDD 3.3 V, OUT → GPIO32.
- No skin contact → AD8232 lead-off → `L,1` (if DRLB wired), signal noisy.
- Use saline wet sponges for a quick test instead of electrodes.
- False BPM: raise `R_THRESHOLD_MV`.
