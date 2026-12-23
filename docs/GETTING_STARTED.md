# Getting Started with RUST_scope

This guide is for first-time users who want to get RUST_scope running on a Windows PC.

## 1. Choose how you want to use RUST_scope

There are two different ways to use the project:

- **Run a ready-to-use application:** use a prebuilt `rust_scope.exe`, if one is provided by the project.
- **Build the application from source:** install Rust and the required Windows build tools, then compile the project yourself.

At the time this guide was written, the GitHub repository does not publish a downloadable executable in its Releases section. Therefore, to run the current version, follow the build-from-source instructions in the [Installation Guide](INSTALLATION.md).

## 2. Prepare Windows

Before building, make sure the following are installed:

- Windows 10 or Windows 11, 64-bit.
- Rust stable with the MSVC toolchain.
- Microsoft C++ build tools (MSVC) and a Windows SDK.
- Git (optional if you download the repository as a ZIP).

For detailed, beginner-friendly installation steps, see [Installation Guide — Install Rust on Windows](INSTALLATION.md).

## 3. Download the project

You can download the source code without using Git commands:

1. Open the [RUST_scope GitHub repository](https://github.com/Gustavomurta/RUST_scope).
2. Click the green **Code** button.
3. Select **Download ZIP**.
4. When the download finishes, extract the ZIP to a folder where you have permission to write, for example `C:\Users\YourName\Documents\RUST_scope`.

Alternatively, if Git is installed, open PowerShell and run:

```powershell
git clone https://github.com/Gustavomurta/RUST_scope.git
cd RUST_scope
```

## 4. Build and start the application

1. Open **PowerShell** or **Windows Terminal**.
2. Change directory to the extracted or cloned project folder. For example:

```powershell
cd "$HOME\Documents\RUST_scope"
```

3. Check the project:

```powershell
cargo check
```

4. Build and run the release version:

```powershell
cargo run --release
```

To build without starting the application, run:

```powershell
cargo build --release
```

The executable is created at:

```text
target\release\rust_scope.exe
```

## 5. Start with the internal simulator

You can explore the application without connecting a physical oscilloscope:

1. Start RUST_scope.
2. Select the internal simulator as the acquisition source, if it is not already selected.
3. Use **RUN** to start continuous waveform display.
4. Use **STOP** to stop acquisition.
5. Use **SINGLE** to request a single acquisition.
6. Explore the channel, timebase, trigger, and measurement controls.

The simulator does not require the TBS1062 or its WinUSB driver.

## 6. Connect a Tektronix TBS1062

To acquire data from the physical oscilloscope:

1. Install the WinUSB driver for the TBS1062, following the [Installation Guide](INSTALLATION.md).
2. Connect the powered-on oscilloscope to the PC using USB.
3. Start RUST_scope and select the Tektronix TBS1062 acquisition source.
4. Confirm that the instrument is detected and that a valid signal is connected to the selected channel.

**Electrical safety:** follow the oscilloscope and probe specifications. The probe ground is normally connected to protective earth. Never defeat the protective earth connection, and do not connect the ground clip to a point at a hazardous or different electrical potential.

## 7. Load an example waveform

You can test capture loading without connecting the oscilloscope:

1. Open the [Sample Captures folder](../samples/captures/).
2. Download one of the example CSV files.
3. In RUST_scope, use **LOAD CAPTURE** in the **CAPTURE FILE** section.
4. Select the downloaded CSV file.
5. Check that the waveform and saved channel settings are displayed.

The sample files contain CH1 and CH2 data from a Tektronix TBS1062. Their metadata includes vertical scales, probe attenuation, timebase, and other acquisition settings. See the [Sample Captures guide](../samples/captures/README.md) for details.

## 8. Learn the application

For details about controls and measurements, read the [User Manual](USER_MANUAL.md).

For driver installation, building, and troubleshooting, see the [Installation Guide](INSTALLATION.md).
