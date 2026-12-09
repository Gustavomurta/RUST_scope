

# Rust Oscilloscope — Stage 1

Initial prototype for Windows 11, built using Rust + eframe/egui.

I have a great appreciation for oscilloscopes. I have been studying them since the 1980s.
I have always wanted to develop a graphical interface for a digital storage oscilloscope.

However, I am a hardware specialist, not a software one. That is why I decided to develop this project using ChatGPT.
I chose the Rust language because it is efficient and modern, even though I only have a basic understanding of it.

To my great surprise, ChatGPT complied with all my requests and developed the entire program! Incredible!
After a day of development, the first prototype was ready.

## What this stage includes

- Window initially sized at 1920 × 1080 (resizable).
- Waveform area with a 10 × 8 division grid.
- Two simultaneous channels:
- CH1: yellow
- CH2: cyan
- Independent mathematical signal generators (sine waves).
- Controls for amplitude, frequency, V/div, and ms/div.
- RUN, STOP, and SINGLE buttons (SINGLE is currently just a state indicator; actual single-acquisition functionality will be implemented later).
- Panel for illustrative measurements.

## Building on Windows 11

Install Rust via the official website: https://www.rust-lang.org/tools/install

Open PowerShell in this folder and run:

```powershell
cargo check
cargo build --release
```

During the first build, Cargo will download the necessary dependencies.






