# Installation Guide

## 1. System requirements

- Windows 10 or Windows 11.
- Rust stable toolchain and Cargo.
- Git.
- Tektronix TBS1062 oscilloscope (for physical-instrument acquisition).
- USB cable for connecting the oscilloscope to the PC.

## 2. Install Rust on Windows

**This section is for users who want to build RUST_scope from source.** If you only want to run an already-built `rust_scope.exe`, you do not need Rust, Cargo, or the Microsoft C++ build tools.

Rust is installed with the official **rustup** installer. The steps below are intended for Windows 10/11 64-bit.

### Step 1 — Check the Microsoft C++ build tools (required for building with MSVC)

**You do not need to install the full Visual Studio IDE.** The Rust stable MSVC toolchain needs the Microsoft C++ linker (MSVC) and a Windows SDK. These components are installed either with Visual Studio Community or with the standalone Build Tools for Visual Studio.

If the required components are already installed on your PC, skip to Step 2. If you are not sure, follow the check below:

1. Open **Visual Studio Installer** from the Windows Start menu.
2. Find your Visual Studio or Build Tools installation and click **Modify**.
3. Check whether **Desktop development with C++** is selected.
4. Confirm that the MSVC C++ build tools and a Windows 10 or Windows 11 SDK are selected in the installation details.
5. If they are missing, select them and click **Install** (or **Modify**) to add the components.

If Visual Studio Community is not installed, you can install either **Visual Studio Community** or the smaller **Build Tools for Visual Studio** from the [Visual Studio downloads page](https://visualstudio.microsoft.com/downloads/). Select the **Desktop development with C++** workload. You do not need to install a second copy of Visual Studio if the required C++ components are already present.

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

### Step 4 — Configure an editor for Rust

Visual Studio Community and Visual Studio Code are different applications:

- **Visual Studio Community** provides the Microsoft C++ build tools and debugger components used by the Windows MSVC toolchain. It is not required as the source-code editor for this project.
- **Visual Studio Code (VS Code)** is the recommended lightweight editor for working with the RUST_scope Rust source code.

To configure VS Code:

1. Download and install [Visual Studio Code](https://code.visualstudio.com/).
2. Open VS Code.
3. Open the Extensions view with `Ctrl+Shift+X`.
4. Search for **rust-analyzer** and install the extension published by the Rust project.
5. Use **File → Open Folder** to open the local `RUST_scope` project folder.
6. Open the integrated terminal with **Terminal → New Terminal**. The terminal should open in the project folder.
7. Run `cargo check` to check the project, or `cargo build --release` to compile it.

The rust-analyzer extension provides Rust code analysis, diagnostics, code completion, navigation, and editor integration. Cargo remains responsible for building the application.

If you prefer another editor, you can still build RUST_scope from PowerShell using Cargo. VS Code is recommended here because of its rust-analyzer integration.

### Step 5 — Download and build RUST_scope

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
