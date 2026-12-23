# RUST_scope

**A Windows oscilloscope application written in Rust.**

RUST_scope is a graphical application for acquiring, displaying, measuring, saving, and reviewing waveform data. It currently supports the Tektronix TBS1062 through USBTMC/SCPI communication and includes an internal waveform simulator.

**Designed to be adaptable:** RUST_scope can be adapted to other digital oscilloscopes that provide a USB interface using the USBTMC protocol and SCPI commands. Each instrument may require a specific hardware communication implementation and SCPI command mapping; compatibility with other models must be implemented and tested before they can be considered supported.

## Main features

- CH1 and CH2 waveform display.
- RUN, STOP, and SINGLE acquisition controls.
- Tektronix TBS1062 USBTMC communication.
- Independent channel vertical scale and position.
- Independent channel coupling selection (AC, DC, and GND) for the TBS1062.
- Probe attenuation selection: 1X, 10X, and 100X.
- Horizontal timebase display and configuration.
- Trigger controls and waveform visualization.
- Automatic measurements for each channel: FREQ, Vpp, Vmax, Vmin, Vmean, Vrms, Period, Duty, Rise, and Fall.
- Time measurements with cursors A and B.
- Amplitude measurements with cursors C and D.
- Permanently visible MEASUREMENTS panel.
- Dark and Light interface themes.
- JPEG screenshots.
- Capture save and load.
- CSV waveform data support.

## Supported acquisition sources

| Source | Interface | Status |
|---|---|---|
| Tektronix TBS1062 | USBTMC / SCPI over USB | Supported |
| Internal waveform simulator | Software | Supported |
| Other USBTMC / SCPI oscilloscopes | USB | Adaptation possible; model-specific implementation and testing required |

## User interface

### Dark mode
![RUST_scope Dark Mode](images/Rust_scope_20261221_170241.jpg)

### Light mode
![RUST_scope Light Mode](images/Rust_scope_20261221_170228.jpg)

## Requirements

- Windows 10 or Windows 11.
- Rust stable toolchain and Cargo.
- A USB cable to connect the TBS1062 when using the physical instrument.
- WinUSB driver installed for the TBS1062. See the [Installation Guide](docs/INSTALLATION.md).

## Build

Open PowerShell in the repository directory:

```powershell
cargo check
cargo build --release
```

The executable is generated at `target\release\rust_scope.exe`.

## Documentation

Start with the [documentation index](docs/README.md).

- [Getting Started](docs/GETTING_STARTED.md)
- [User Manual](docs/USER_MANUAL.md)
- [Installation Guide](docs/INSTALLATION.md)
- [Software Architecture](docs/ARCHITECTURE.md)
- [Tektronix TBS1062 Hardware Interface](docs/HARDWARE_TBS1062.md)
- [Probe Configuration](docs/PROBE_CONFIGURATION.md)
- [Acquisition System](docs/ACQUISITION.md)
- [Development History](docs/DEVELOPMENT_HISTORY.md)
- [Changelog](CHANGELOG.md)
- [Sample Captures](samples/captures/README.md)

## Project information

- Language: Rust (Edition 2024)
- GUI: eframe / egui
- USB access: nusb
- Current package version: 1.5.6
- Platform: Windows

## License

MIT License. See [LICENSE](LICENSE).

## Author

Project created by Gustavo Murta, with development assistance from ChatGPT.
