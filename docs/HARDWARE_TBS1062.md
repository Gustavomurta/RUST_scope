# Tektronix TBS1062 Hardware Interface

## 1. Overview

RUST_scope communicates with the Tektronix TBS1062 through USBTMC (USB Test and Measurement Class) and SCPI commands. The Windows USB device is accessed through the WinUSB driver using the Rust `nusb` crate.

## 2. USB identification

The current driver uses the following device/interface configuration:

| Parameter | Value |
|---|---|
| Vendor ID | `0x0699` |
| Product ID | `0x03B0` |
| Interface | `0` |
| IN endpoint | `0x85` |
| OUT endpoint | `0x06` |

These values describe the currently implemented TBS1062 connection path.

## 3. Source code

The instrument driver is implemented in:

```text
src/acquisition/tek_scope.rs
```

The module handles USB device discovery, interface access, USBTMC message framing, SCPI communication, waveform block parsing, and conversion of instrument samples.

## 4. SCPI and waveform acquisition

The driver uses SCPI queries and commands to read instrument setup and waveform data. Examples used by the implementation include:

| Purpose | SCPI example |
|---|---|
| Read CH1 setup | `CH1?` |
| Read CH2 setup | `CH2?` |
| Read horizontal timebase | `HORIZONTAL:MAIN:SCALE?` |
| Stop acquisition | `ACQUIRE:STATE STOP` |
| Resume acquisition | `ACQUIRE:STATE RUN` |
| Request waveform data | `CURVE?` |

The driver parses IEEE 488.2 definite-length binary blocks and converts the returned waveform samples using the instrument's waveform encoding and scaling information.

## 5. Dual-channel acquisition

In the dual-channel acquisition path, the application stops the instrument acquisition, reads CH1 and CH2, and then resumes acquisition. Both channel records are delivered to the application together. This is intended to keep both traces associated with the same frozen instrument acquisition.

Single-channel operation follows its own acquisition path.

## 6. Session management

The driver supports reusing a USBTMC session during an acquisition task. Setup refresh is performed asynchronously and coordinated with acquisition work to avoid overlapping USBTMC sessions.

## 7. Setup refresh

The application refreshes selected instrument settings, including horizontal timebase and channel scale/position. The refresh is not a complete readback of every front-panel setting. In particular, do not assume that coupling, probe attenuation, bandwidth, or trigger configuration is fully synchronized unless the application explicitly exposes and implements that behavior.

## 8. Diagnostics

The source includes optional timing diagnostics controlled by the environment variable:

```powershell
$env:RUST_SCOPE_TRACE_TIMING = "1"
cargo run --release
```

Use the TBS1062 and its manuals for instrument-specific electrical limits, grounding, and safe measurement procedures.
