# RUST_scope

**RUST Scope** is a Windows desktop oscilloscope application developed in Rust. It provides a graphical interface for viewing and measuring waveforms, with USBTMC/SCPI communication for the Tektronix TBS1062 digital storage oscilloscope.

Project created and developed by me.

Rust programming and implementation developed with assistance from ChatGPT.

**Platform:** Windows 10/11  
**Current instrument integration:** Tektronix TBS1062  
**Application version:** 1.5.6

## Screenshots

<h3>Dark mode</h3>

<img width="1920" height="1009" alt="rust_scope_20261209_173535" src="https://github.com/user-attachments/assets/11ecfcd1-f071-4150-b7e9-a7368e7584d9" />

<h3>Light mode</h3>

<img width="1920" height="1009" alt="rust_scope_20261209_173540" src="https://github.com/user-attachments/assets/ba58e7c5-024b-41c1-886e-feaa68758362" />

## Main features

- Two-channel waveform display (CH1 and CH2).
- Independent channel enable/disable controls.
- Independent vertical scale and position controls.
- Independent probe attenuation settings for CH1 and CH2: **1X, 10X and 100X**.
- Horizontal TIMEBASE control.
- Trigger configuration and waveform measurements.
- Dark and light display themes.
- Acquisition status and measurement information.

## Tektronix TBS1062 connection

RUST_scope communicates with the TBS1062 using **USB Test and Measurement Class (USBTMC)** and **SCPI** commands.

The application reads the instrument's front-panel setup, including:

- Horizontal timebase.
- CH1 and CH2 vertical scales.
- CH1 and CH2 vertical positions.
- CH1 and CH2 probe attenuation.
- Trigger settings.

Channel probe attenuation is configured independently. The selected value is sent to the instrument and checked against its reported setup. Make sure the value selected in RUST_scope matches the physical probe switch (1X, 10X or 100X).

## SAVE CAPTURE and LOAD CAPTURE

Waveform captures can be saved to CSV files and loaded again later.

### SAVE CAPTURE

- Opens a **Save As** dialog so you can select the destination folder and filename.
- Saves the waveform samples for CH1 and CH2.
- Includes acquisition and instrument setup information in the CSV metadata, such as:
  - Date and time saved.
  - Horizontal TIMEBASE.
  - Sample interval and record length.
  - Probe attenuation for each channel.
  - Vertical scale and vertical position for each channel.

The timestamp used in the filename is the same timestamp recorded in the CSV metadata.

### LOAD CAPTURE

- Opens a file selection dialog to load a previously saved CSV capture.
- Restores the CH1 and CH2 waveform data.
- Restores the capture's TIMEBASE, vertical scales, probe attenuation and vertical positions.
- Displays the loaded filename in the capture status.
- Holds the loaded waveform for inspection instead of replacing it with a new acquisition.

The setup displayed with a loaded capture comes from the CSV file. Delayed updates from the physical oscilloscope do not overwrite the loaded capture parameters.

## SAVE SCREENSHOT

- Saves an image of the oscilloscope display in JPEG format.
- Opens a **Save As** dialog to select the filename and destination.
- Suggests a filename containing the current date and time.
- Displays a confirmation message after the image is saved.

## Build

The project uses Rust and Cargo.

From the repository directory, run:

```powershell
cargo check
cargo build --release
```

The release executable is generated under:

```text
target/release/rust_scope.exe
```

## Project status

RUST_scope is under active development. The current instrument integration is for the Tektronix TBS1062. Other oscilloscope models may require additional instrument-specific communication and waveform handling.

