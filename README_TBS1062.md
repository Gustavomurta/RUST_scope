# Tektronix TBS1062 integration

The `src/acquisition/tek_scope.rs` module is a Rust implementation of the USBTMC sequence validated by the Go project `TBS1062_CURVE_V04`.

## Implemented features

- Detects the instrument by VID `0x0699` / PID `0x03B0`.
- Claims interface 0 and opens Bulk IN endpoint `0x85` and Bulk OUT endpoint `0x06`.
- Sends USBTMC `DEV_DEP_MSG_OUT` and `REQUEST_DEV_DEP_MSG_IN` messages with tags and inverse tags.
- Reads fragmented responses until the EOM bit is set.
- Does not wait for the optional padding byte, matching the behavior observed with the tested TBS1062 and Go V03/V04.
- Selects CH1/CH2, configures RPBINARY, one-byte samples, points 1 through 2500, and queries `WFMPre?` / `CURVE?`.
- Decodes IEEE 488.2 binary blocks and converts samples to volts using YMULT, YZERO, and YOFF.
- Reads each channel's vertical SCALE and POSITION settings.
- Reads the main horizontal timebase with `HORIZONTAL:MAIN:SCALE?`.
- Supports a dual-channel capture from one frozen acquisition record.

## Windows dependency

The project uses `nusb = 0.2.9`. On Windows, the device/interface must be associated with the WinUSB driver so that `nusb` can access it. Installing libusb is not required.

## Module API

```rust
use crate::acquisition::tek_scope::{acquire, Channel};

let waveform = acquire(Channel::Ch1)?;
// waveform.samples_v: Vec<f32>
// waveform.x_increment_s: sample interval in seconds
// waveform.x_zero_s: timestamp of the first sample
// waveform.volts_per_div: vertical scale in volts/division
// waveform.position_div: vertical position in divisions
// waveform.timebase_s_div: horizontal scale in seconds/division
```

## Build

```powershell
cargo check
cargo test
cargo run --release
```
