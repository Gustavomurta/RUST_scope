# RUST_scope User Manual

## 1. Introduction

RUST_scope is a Windows desktop oscilloscope application written in Rust. It provides an internal waveform simulator and acquisition support for the Tektronix TBS1062 through USBTMC/SCPI.

## 2. Safety precautions

**DANGER — RISK OF ELECTRIC SHOCK**

The TBS1062 is connected to the PC through a USB cable. The USB connection can create an electrical path between the oscilloscope and the computer.

- Do not measure AC voltages or hazardous circuits unless the measurement is explicitly within the oscilloscope and probe specifications.
- Never exceed the maximum input voltage or probe ratings.
- Check grounding requirements and measurement category before connecting a probe.
- Never remove or defeat the protective earth connection.
- An incorrect connection can damage the oscilloscope, PC, USB port, or other equipment.

The oscilloscope ground clip is normally connected to protective earth. Connecting it to a point with a different electrical potential can cause a short circuit, equipment damage, or electric shock.

When in doubt, do not make the measurement. Consult the oscilloscope and probe manuals before proceeding.

## 3. Main window

The application window contains the waveform display, channel controls, timebase and trigger controls, measurement panel, screenshot controls, and acquisition status.

The interface supports Dark and Light themes.

## 4. Acquisition source

RUST_scope provides two acquisition sources:

- **Internal simulator:** generates software waveforms and does not require the TBS1062.
- **Tektronix TBS1062:** communicates with the physical instrument through USBTMC/SCPI over USB. The WinUSB driver must be installed for the instrument.

## 5. Acquisition controls

- **RUN:** starts repeated acquisition.
- **STOP:** requests that acquisition stop. A USB transfer already in progress may finish before the worker stops.
- **SINGLE:** requests one acquisition and leaves the display showing the received record.

The exact acquisition behavior depends on the selected source and channel configuration.

## 6. Channel configuration

CH1 and CH2 have independent controls, including channel enable, vertical scale, vertical position, and probe attenuation.

Probe attenuation options are 1X, 10X, and 100X. The selected value is used by the application when interpreting and displaying the channel voltage. The physical probe must be set to the matching attenuation.

### Channel coupling (Tektronix TBS1062)

In TBS1062 mode, CH1 and CH2 provide independent input coupling controls:

- **AC:** AC coupling.
- **DC:** DC coupling.
- **GND:** ground coupling.

The selected coupling is sent to the corresponding channel of the TBS1062. RUST_scope reads the channel setup back from the instrument to confirm the setting and refresh the displayed setup. CH1 and CH2 can use different coupling settings.

When using the TBS1062, the application can refresh instrument timebase and channel scale/position values, as well as channel coupling. Refer to [Probe Configuration](PROBE_CONFIGURATION.md).

## 7. Timebase

The horizontal timebase is displayed in seconds, milliseconds, or microseconds per division as appropriate.

In TBS1062 mode, the application reads the instrument timebase. In simulator mode, the timebase is controlled locally by the application.

## 8. Trigger controls

The interface provides trigger source, slope, mode, and level controls, as well as a force-trigger action.

**Current limitation:** these trigger controls are used by the internal simulator. They do not constitute a complete remote trigger-configuration interface for the TBS1062.

## 9. Measurements

The MEASUREMENTS tab contains the **AUTOMATIC MEASUREMENTS** panel. It is displayed for the currently shown acquisition and presents separate measurement columns for CH1 and CH2.

The panel reports the following measurements for each channel:

| Measurement | Meaning | Unit |
|---|---|---|
| FREQ | Signal frequency | Hz (displayed with an appropriate scale, such as kHz) |
| Vpp | Peak-to-peak voltage | V |
| Vmax | Maximum voltage | V |
| Vmin | Minimum voltage | V |
| Vmean | Mean voltage | V |
| Vrms | Root-mean-square voltage | V |
| Period | Signal period | s (displayed with an appropriate scale, such as µs) |
| Duty | Duty cycle | % |
| Rise | Rise time | s (displayed with an appropriate scale) |
| Fall | Fall time | s (displayed with an appropriate scale) |

The values are calculated from the waveform of the currently displayed acquisition. CH1 and CH2 are measured independently. The panel therefore updates to reflect the waveform currently being viewed, including a loaded capture.

### Cursor measurements

- **Cursors A and B:** vertical cursors used for time measurements.
- **Cursors C and D:** horizontal cursors used for amplitude measurements.

The cursor readouts report the corresponding differences based on cursor positions.

## 10. Screenshots and captures

The screenshot function saves the displayed image as a JPEG file. The screenshot destination can be configured in the application.

### Loading a capture

Use **Load Capture** to open a previously saved waveform file or a supported Tektronix datalog CSV file.

1. If an acquisition is running, stop it before loading the file so the incoming acquisition does not immediately replace the waveform being reviewed.
2. Select **Load Capture** in the application.
3. In the file-selection dialog, locate and select the capture or supported CSV file.
4. Confirm that the waveform is displayed and that the channel configuration shown by the application matches the file.

When the file contains the relevant metadata, RUST_scope restores the waveform data and acquisition settings, including channel vertical scales, vertical positions, horizontal timebase, and probe attenuation. Check the displayed settings after loading, especially the probe attenuation, and make sure the physical probe setting matches when returning to live measurements.

The two [sample TBS1062 datalog CSV files](../samples/captures/README.md) can be used to test the loading workflow. They contain CH1 and CH2 waveform data and metadata from a Tektronix TBS1062.

**Important:** loading a capture is for reviewing previously recorded data. It does not reconnect to the oscilloscope or resume live acquisition. To acquire a new waveform, return to the desired acquisition source and use the acquisition controls.

Capture save/load and CSV waveform support are available for recording and reviewing waveform data. The screenshot function is separate: it saves an image of the display, not the waveform data file.

## 11. Status information

The status area at the bottom of the application reports acquisition and file-operation messages.

For installation and driver setup, see the [Installation Guide](INSTALLATION.md).
