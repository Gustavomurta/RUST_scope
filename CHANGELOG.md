# Changelog

Notable project changes are recorded here. Historical implementation notes are preserved under [docs/history](docs/history/).

## [1.5.6] - December 2026

- Added asynchronous refresh of selected TBS1062 front-panel setup values.
- Refreshed horizontal timebase and CH1/CH2 vertical scale and position.
- Added independent CH1 and CH2 input coupling controls for AC, DC, and GND in TBS1062 mode, with instrument readback verification.
- Added the AUTOMATIC MEASUREMENTS panel for both channels, reporting frequency, Vpp, Vmax, Vmin, Vmean, Vrms, period, duty cycle, rise time, and fall time from the currently displayed acquisition.
- Kept the MEASUREMENTS panel permanently visible and removed the separate Show measurements option.
- Continued the existing dual-channel acquisition and display workflow.
- Improved capture review so loaded waveform settings, including the horizontal timebase, remain displayed instead of being overwritten by a later setup refresh.

## [1.5.5]

- Established a common vertical reference for CH1 and CH2.
- Applied independent channel scales and instrument position values.
- Retained the SRI signed-byte waveform acquisition path.

## [1.5.0]

- Reused a persistent USBTMC session during RUN/SINGLE acquisition tasks.
- Removed the artificial 200 ms host-side delay between completed records.
- Added a bounded one-record result channel to limit queued stale waveforms.

## Earlier development

See [Development History](docs/DEVELOPMENT_HISTORY.md) and the preserved stage notes in [docs/history](docs/history/).

> Version entries summarize the documented development milestones. Consult the repository tags and commit history for exact release dates and source revisions.
