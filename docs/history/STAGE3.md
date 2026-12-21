# RUST_Scope — Stage 3: RUN / STOP / SINGLE with the Tektronix TBS1062

This stage adds repeated USBTMC acquisitions using the TBS1062 driver validated in Stage 2.

## Controls

- **RUN**: starts repeated acquisitions from the selected physical channel (CH1 or CH2).
- **STOP**: asks the worker to stop after the current USB transfer completes. The transfer may take up to the driver-configured timeout (5 seconds) to return.
- **SINGLE**: requests exactly one new record and leaves the display frozen after it is received.
- **ACQUIRE ONCE FROM TBS1062**: performs the same action as SINGLE, provided as a convenient test control in the acquisition-source panel.

## Operation

- USB communication runs on a separate thread.
- Each record is still an independent `CURVE?` query; the TBS1062 is not treated as a continuous USB data stream.
- In RUN mode, there is a nominal 200 ms pause between records, in addition to the time required for USB communication.
- STOP does not forcibly interrupt a blocked USB transfer. It signals the worker to stop after the current operation.
- The simulator retains its previous behavior.

## Recommended test

1. Run `cargo check` and `cargo run --release`.
2. Enable **Use Tektronix TBS1062** and select CH1.
3. Press RUN and verify that the waveform and acquisition timestamp update repeatedly.
4. Press STOP and verify that updates stop after the current transfer completes.
5. Press SINGLE and verify that one record is received and the display remains frozen.
6. Repeat the test with CH2.

Stage 3 was not compiled in the original development environment because `cargo` and `rustc` were unavailable. Run `cargo check` on Windows before testing with the physical oscilloscope.
