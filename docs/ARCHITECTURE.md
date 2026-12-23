# Software Architecture

## 1. Overview

RUST_scope is a Windows desktop application written in Rust. The graphical interface uses eframe/egui, and USB communication with the Tektronix TBS1062 uses the `nusb` crate.

## 2. Main components

### Application and user interface

`src/main.rs` currently contains most application and interface logic, including:

- Application initialization and GUI update.
- Waveform display and channel controls.
- Timebase and trigger interface.
- Measurement cursors and measurement panel.
- Acquisition worker coordination.
- Screenshot and capture operations.
- Simulator behavior and source selection.

### Acquisition module

`src/acquisition/mod.rs` exposes the acquisition driver module.

### Tektronix driver

`src/acquisition/tek_scope.rs` implements the TBS1062 USBTMC/SCPI path, including device access, session handling, SCPI requests, waveform transfer, binary block parsing, and waveform conversion.

## 3. Technology stack

| Area | Technology |
|---|---|
| Language | Rust, Edition 2024 |
| GUI | eframe / egui |
| USB access | nusb |
| Date/time | chrono |
| Image output | image |
| Target platform | Windows |

## 4. Acquisition and GUI separation

Instrument communication runs in a worker thread rather than blocking the GUI update loop. Messages carry acquisition results and setup information between the worker and the interface.

A bounded result channel is used to limit the number of pending waveform records.

## 5. Version information

The Cargo package version and the application version constant should be kept synchronized. The documented project version is 1.5.6; verify both source locations when preparing a release.

## 6. Design considerations

- Keep USBTMC transactions coordinated so setup refresh and acquisition do not access the instrument concurrently.
- Keep hardware-specific communication inside the acquisition driver.
- Avoid blocking the GUI during USB operations.
- Preserve the simulator as a hardware-independent way to exercise the interface.
- Keep capture metadata consistent with displayed channel settings and probe attenuation.

## 7. Possible future refactoring

As the application grows, the large `main.rs` can be divided into focused modules for display, channel configuration, trigger controls, measurements, capture storage, and screenshots. This is a future architectural direction, not a description of the current file layout.
