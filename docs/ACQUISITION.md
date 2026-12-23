# Acquisition System

## 1. Acquisition sources

RUST_scope supports two acquisition sources:

- **Simulator:** generates waveform data in software.
- **Tektronix TBS1062:** obtains waveform data through USBTMC/SCPI over USB.

## 2. RUN, STOP, and SINGLE

- **RUN** requests repeated acquisitions.
- **STOP** signals the acquisition worker to stop. A USB operation already in progress may need to complete first.
- **SINGLE** requests one record or one configured acquisition cycle and then leaves the display frozen.

## 3. TBS1062 dual-channel operation

For dual-channel acquisition, the driver coordinates the instrument state and transfers CH1 and CH2 while the instrument is stopped, then returns the instrument to RUN. The pair is published to the user interface together.

This differs from the earlier sequential-read implementation, which did not guarantee that both records belonged to the same frozen acquisition. The earlier implementation notes are retained in [history](history/).

## 4. Setup synchronization

When the TBS1062 source is enabled, the application can asynchronously read the horizontal timebase and channel setup values. The setup includes each channel's probe factor, vertical scale, vertical position, and input coupling (AC, DC, or GND), together with the trigger setup values currently read by the application.

The application also sends channel coupling changes through the instrument-control worker. After a coupling command, it reads the front-panel setup back from the TBS1062 and updates the application state from the confirmed values.

The setup refresh and acquisition worker coordinate access to the USBTMC device to avoid overlapping sessions.

Not every front-panel setting is currently refreshed. Refer to [Hardware TBS1062](HARDWARE_TBS1062.md).

## 5. Channel display

Each channel has its own vertical scale and position. The application uses a common plot reference for channel placement and applies the instrument's channel position values when available.

Probe attenuation is a separate channel setting and must match the physical probe. See [Probe Configuration](PROBE_CONFIGURATION.md).

## 6. Software structure

The acquisition worker performs instrument communication outside the GUI update loop. Acquired records are passed to the interface through a bounded communication channel so that the application does not accumulate an unlimited backlog of old waveforms.

## 7. Validation checklist

When testing a physical TBS1062:

1. Confirm that Windows recognizes the instrument through WinUSB.
2. Select the TBS1062 acquisition source.
3. Confirm that setup values refresh, including channel coupling.
4. Test RUN, STOP, and SINGLE.
5. Test CH1 and CH2 independently.
6. Test AC, DC, and GND coupling on each channel and confirm the instrument readback.
7. Test dual-channel acquisition and compare the displayed channel positions with the instrument.
8. Verify that probe attenuation settings match the physical probes.
9. Confirm that capture save/load retains the intended waveform and channel metadata.

Hardware validation must be performed with the actual instrument. A simulator test does not verify USBTMC communication.
