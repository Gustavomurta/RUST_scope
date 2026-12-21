# Installation Guide

## 1. System requirements

- Windows 10 or Windows 11.
- Rust stable toolchain and Cargo.
- Git.
- Tektronix TBS1062 oscilloscope (for physical-instrument acquisition).
- USB cable for connecting the oscilloscope to the PC.

## 2. Install the WinUSB driver

**Installing the WinUSB driver is necessary for Windows to recognize and communicate with the Tektronix TBS1062 through RUST_scope.**

The WinUSB driver can be installed using Zadig. Installation instructions and download:

https://xbofs.win/zadig.html

After installing the driver:

1. Connect the TBS1062 to the PC using the USB cable.
2. Open Windows Device Manager.
3. Verify that the instrument is recognized with the WinUSB driver.
4. Restart RUST_scope if it was already running.

**Important:** Select the Tektronix TBS1062 carefully in Zadig. Installing or replacing the driver for the wrong USB device may affect that device's normal operation.

## 3. Download the project

Clone the repository:

```powershell
git clone https://github.com/Gustavomurta/RUST_scope.git
cd RUST_scope
```

## 4. Build the application

Check the Rust installation:

```powershell
rustc --version
cargo --version
```

Check and build the project:

```powershell
cargo check
cargo build --release
```

The executable is generated at:

```text
target\release\rust_scope.exe
```

To run it from the project directory:

```powershell
cargo run --release
```

## 5. Connect the oscilloscope

1. Power on the TBS1062.
2. Connect it to the PC using USB.
3. Confirm that the WinUSB driver is installed for the instrument.
4. Start RUST_scope and select the Tektronix TBS1062 acquisition source.

The internal simulator can be used without a physical oscilloscope.

## 6. Troubleshooting

### The TBS1062 is not detected

- Check the USB cable and connections.
- Verify that the oscilloscope is powered on.
- Check Windows Device Manager.
- Confirm that WinUSB is installed for the TBS1062, not for a different USB device.
- Restart RUST_scope after correcting the driver.

### Build errors

- Confirm that the Rust stable toolchain is installed.
- Run `cargo check` and review the reported compiler errors.
- Verify that Cargo can access the required dependencies.

### No waveform is displayed

- Check the USB connection and driver.
- Verify that the correct acquisition source is selected.
- Confirm that the oscilloscope is operating normally and that the selected channel has a valid signal.

## 7. Electrical safety warning

**DANGER — RISK OF ELECTRIC SHOCK**

The oscilloscope is connected to the PC through a USB cable. This connection can create an electrical path between the oscilloscope and the computer.

- Do not measure AC voltages or hazardous circuits unless the measurement is explicitly within the oscilloscope and probe specifications.
- Never exceed the maximum input voltage or probe ratings.
- Check grounding requirements and measurement category before connecting a probe.
- Never remove or defeat the protective earth connection.
- An incorrect connection can damage the oscilloscope, PC, USB port, or other connected equipment.

The oscilloscope ground clip is normally connected to protective earth. Connecting it to a point at a different electrical potential can cause a short circuit, equipment damage, or electric shock.

When in doubt, do not make the measurement. Consult the oscilloscope and probe manuals before proceeding.
