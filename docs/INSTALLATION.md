# Installation Guide

## 1. System requirements

- Windows 10 or Windows 11.
- Rust stable toolchain and Cargo.
- Git.
- Tektronix TBS1062 oscilloscope (for physical-instrument acquisition).
- USB cable for connecting the oscilloscope to the PC.

## 2. Install Rust on Windows

**This section is for users who want to build RUST_scope from source.** If you only want to run an already-built `rust_scope.exe`, installing Rust is not required.

Rust is installed with the official **rustup** installer. The steps below are intended for Windows 10/11 64-bit.

### Step 1 — Install the Microsoft C++ build tools

Rust's Windows MSVC toolchain needs Microsoft's C++ linker and Windows SDK.

1. Open the [Visual Studio downloads page](https://visualstudio.microsoft.com/downloads/).
2. Download **Visual Studio Community** (the free edition for individual developers) or the **Build Tools for Visual Studio**.
3. Run the installer.
4. In the Workloads tab, select **Desktop development with C++**.
5. Make sure the MSVC C++ build tools and a Windows 10 or Windows 11 SDK are selected.
6. Click **Install** and wait for setup to finish.

If Visual Studio Community is already installed, open **Visual Studio Installer**, choose **Modify**, and select **Desktop development with C++**. You do not need to install a second copy of Visual Studio just for Rust.

### Step 2 — Install Rust

1. Open the official [Rust installation page](https://rust-lang.org/tools/install/).
2. Download the **rustup-init.exe (x64)** installer for a standard 64-bit Windows PC.
3. Run the downloaded installer.
4. Accept the default installation options. The recommended default for Windows is the **stable MSVC toolchain**.
5. When the installer finishes, close and reopen PowerShell or Windows Terminal so the updated PATH is loaded.

Use only the official Rust website for the installer. Do not download Rust installers from third-party sites.

### Step 3 — Check that Rust is installed

1. Open **Windows Terminal** or **PowerShell**.
2. Type the following commands, one at a time:

```powershell
rustc --version
cargo --version
rustup show
```

If the installation succeeded, the first two commands display version numbers. `rustc` is the Rust compiler; `cargo` downloads dependencies and builds the project.

If Windows says that a command is not recognized, close and reopen the terminal. If the problem remains, check that `%USERPROFILE%\\.cargo\\bin` is in the user's PATH.

### Step 4 — Download and build RUST_scope

After Rust is installed, follow the project download and build instructions in the next sections of this guide. You do not need to install Rust again for future builds; use `rustup update` occasionally to update the toolchain.

Official references:
- [Rust installation (rust-lang.org)](https://rust-lang.org/tools/install/)
- [Microsoft: Set up Rust on Windows](https://learn.microsoft.com/en-us/windows/dev-environment/rust/setup)

## 3. Install the WinUSB driver

**Installing the WinUSB driver is necessary for Windows to recognize and communicate with the Tektronix TBS1062 through RUST_scope.**

The WinUSB driver can be installed using Zadig. Installation instructions and download:

https://xbofs.win/zadig.html

After installing the driver:

1. Connect the TBS1062 to the PC using the USB cable.
2. Open Windows Device Manager.
3. Verify that the instrument is recognized with the WinUSB driver.
4. Restart RUST_scope if it was already running.

**Important:** Select the Tektronix TBS1062 carefully in Zadig. Installing or replacing the driver for the wrong USB device may affect that device's normal operation.

## 4. Download the project

Clone the repository:

```powershell
git clone https://github.com/Gustavomurta/RUST_scope.git
cd RUST_scope
```

## 5. Build the application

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

## 6. Connect the oscilloscope

1. Power on the TBS1062.
2. Connect it to the PC using USB.
3. Confirm that the WinUSB driver is installed for the instrument.
4. Start RUST_scope and select the Tektronix TBS1062 acquisition source.

The internal simulator can be used without a physical oscilloscope.

## 7. Troubleshooting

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

## 8. Electrical safety warning

**DANGER — RISK OF ELECTRIC SHOCK**

The oscilloscope is connected to the PC through a USB cable. This connection can create an electrical path between the oscilloscope and the computer.

- Do not measure AC voltages or hazardous circuits unless the measurement is explicitly within the oscilloscope and probe specifications.
- Never exceed the maximum input voltage or probe ratings.
- Check grounding requirements and measurement category before connecting a probe.
- Never remove or defeat the protective earth connection.
- An incorrect connection can damage the oscilloscope, PC, USB port, or other connected equipment.

The oscilloscope ground clip is normally connected to protective earth. Connecting it to a point at a different electrical potential can cause a short circuit, equipment damage, or electric shock.

When in doubt, do not make the measurement. Consult the oscilloscope and probe manuals before proceeding.
