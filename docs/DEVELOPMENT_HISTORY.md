# Development History

This document consolidates the main documented milestones of RUST_scope. Original stage notes are preserved in [docs/history](history/).

## Stage 2 — TBS1062 single-channel integration

Introduced the Tektronix TBS1062 USBTMC acquisition driver and integrated single-channel waveform capture with the user interface.

## Stage 3 — RUN, STOP, and SINGLE

Added repeated acquisition controls and moved USB communication to a worker thread. STOP requested termination after the current USB transfer; the original implementation included a nominal delay between records.

## Stage 4 — Dual-channel acquisition

Added sequential CH1 and CH2 reads and updated both traces together in the PC interface. At that stage, the two records were not guaranteed to come from the same instrument acquisition.

## Stage 5 — Coordinated dual-channel acquisition

Introduced a stop/read/resume sequence for dual-channel transfer so CH1 and CH2 could be read from the same frozen instrument acquisition. Added synchronization of channel scale, position, and horizontal timebase information.

## Version 1.5.0 — Acquisition performance

Introduced persistent USBTMC session use during acquisition tasks, removed the artificial 200 ms host-side delay, and added a bounded one-record result channel.

## Version 1.5.5 — Common vertical reference

Documented the common vertical plot reference, independent channel scales, and application of instrument channel position values.

## Version 1.5.6 — Setup refresh and session coordination

Added asynchronous refresh of selected TBS1062 setup values, including horizontal timebase and CH1/CH2 scale and position. Coordinated setup refresh and acquisition access to avoid overlapping USBTMC sessions.

## Later interface and capture work

Subsequent application work includes probe attenuation selection, capture save/load, waveform data support, measurement cursors, screenshot controls, and interface refinements. Consult the current source and [Changelog](../CHANGELOG.md) for the latest implemented details.
