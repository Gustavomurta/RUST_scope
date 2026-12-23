# Sample Captures

This directory contains example waveform data captured from a Tektronix TBS1062 and saved in CSV format.

## Capture index

| File | Instrument | Vertical scale CH1 / CH2 | Probe CH1 / CH2 | Timebase | Record length |
|---|---|---:|---:|---:|---:|
| [TBS1062_datalog_data_20261221_170921.csv](TBS1062_datalog_data_20261221_170921.csv) | Tektronix TBS1062 | 5 V/div / 5 V/div | 10X / 10X | 500 µs/div | 2,500 points |
| [TBS1062_datalog_data_20261221_171027.csv](TBS1062_datalog_data_20261221_171027.csv) | Tektronix TBS1062 | 2 V/div / 2 V/div | 10X / 10X | 500 µs/div | 2,500 points |

Both files contain analog waveform data for CH1 and CH2. The CSV metadata also records vertical position, horizontal delay, sample interval, and acquisition date/time.

## Loading a sample

1. Download one of the CSV files above.
2. Open RUST_scope.
3. Use the application's capture loading function to open the downloaded file.
4. Check that the channel traces and acquisition settings are restored as expected.

These files are Tektronix datalog CSV exports. They are provided as sample waveform data; they should not be assumed to be the application's native **Save Capture** format.

## Adding a capture

1. Save or export a capture from the instrument or RUST_scope.
2. Copy the file into this directory.
3. Use a descriptive filename that identifies the instrument and relevant signal or setup.
4. Add a row to the capture index with the source and acquisition settings.

When documenting a capture, include the instrument or simulator source, active channels, signal description, vertical scales, timebase, probe attenuation (1X, 10X, or 100X), and relevant trigger settings.

Only add captures that are suitable for public sharing. Check that files do not contain private or sensitive information.
