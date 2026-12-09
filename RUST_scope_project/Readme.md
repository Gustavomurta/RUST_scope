
# Rust Oscilloscope — Etapa 1

Protótipo inicial para Windows 11, usando Rust + eframe/egui.

## O que esta etapa contém

- Janela inicialmente dimensionada para 1920 × 1080 (redimensionável).
- Área de waveform com grade de 10 × 8 divisões.
- Dois canais simultâneos:
  - CH1 amarelo
  - CH2 azul-ciano
- Geradores matemáticos independentes (senoides).
- Controles de amplitude, frequência, V/div e ms/div.
- Botões RUN, STOP e SINGLE (SINGLE ainda é um marcador de estado; aquisição single real será implementada depois).
- Painel de medições ilustrativas.

## O que ainda NÃO está implementado

- Leitura de arquivo RAW.
- Buffer circular de aquisição.
- Trigger real.
- FFT.
- Comunicação USB com FX2LP.
- Medições calculadas a partir de amostras adquiridas.

## Compilar no Windows 11

Instale Rust pelo site oficial: https://www.rust-lang.org/tools/install

Abra PowerShell nesta pasta e execute:

```powershell
cargo check
cargo run --release
```

Na primeira compilação, Cargo baixa as dependências.

## Formato RAW planejado

- Dois canais, amostras intercaladas.
- Cada amostra é `i16` little-endian.
- Ordem: CH1[0], CH2[0], CH1[1], CH2[1], ...
- Sem cabeçalho no arquivo de amostras.
- Metadados (taxa de amostragem, escalas e offset) ficarão em configuração separada.
