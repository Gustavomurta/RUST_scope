# Probe Configuration

## 1. Purpose

RUST_scope provides a probe attenuation setting for each channel so that the displayed voltage can reflect the attenuation of the connected probe.

## 2. Available settings

Each channel can be configured independently:

- 1X
- 10X
- 100X

The selected software setting must match the physical probe switch or probe attenuation specification.

## 3. Voltage relationship

For a passive probe with an attenuation ratio of N:1:

```text
Voltage at probe tip = Voltage at oscilloscope input × N
```

Examples for a 1 V signal at the oscilloscope input:

| Probe setting | Voltage at probe tip |
|---|---:|
| 1X | 1 V |
| 10X | 10 V |
| 100X | 100 V |

These examples illustrate the attenuation multiplier; they do not represent the maximum safe input voltage.

## 4. Important considerations

- CH1 and CH2 attenuation settings are independent.
- Set the software attenuation to match the actual probe.
- Changing the software setting does not change the physical probe attenuation.
- Check the probe's maximum voltage and frequency ratings.
- Check the TBS1062 input limits and the probe's compensation and grounding requirements.
- Saved captures must retain and restore the correct attenuation metadata for voltage values to be interpreted correctly.

## 5. Accuracy

Displayed voltage accuracy depends on the instrument calibration, probe characteristics, selected attenuation, vertical scale, waveform conversion, and capture metadata. The attenuation multiplier alone does not guarantee measurement accuracy.
