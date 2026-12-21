# Changelog

Notable project changes are recorded here. Historical implementation notes are preserved under [docs/history](docs/history/).

## [1.5.6] - December 2026

- Added asynchronous refresh of selected TBS1062 front-panel setup values.
- Refreshed horizontal timebase and CH1/CH2 vertical scale and position.
- Coordinated setup refresh and acquisition work to avoid overlapping USBTMC sessions.
- Continued the existing dual-channel acquisition and display workflow.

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
