# RUST_Scope - Stage 3: RUN / STOP / SINGLE com Tektronix TBS1062

Esta etapa acrescenta repetição de aquisições USBTMC usando o driver TBS1062 já validado na Stage 2.

## Controles

- **RUN**: inicia aquisições repetidas do canal físico selecionado (CH1 ou CH2).
- **STOP**: solicita que o worker pare depois da transferência USB em andamento. A leitura USB pode levar até o timeout configurado no driver (5 s) para retornar.
- **SINGLE**: solicita exatamente um novo registro e mantém a tela congelada após recebê-lo.
- **ACQUIRE ONCE FROM TBS1062**: ação equivalente a SINGLE para facilitar o teste pelo painel da fonte.

## Funcionamento

- A comunicação USB permanece em uma thread separada.
- Cada registro continua sendo uma consulta `CURVE?` independente; o TBS1062 não está sendo tratado como um fluxo USB contínuo.
- Em RUN, há uma pausa nominal de 200 ms entre registros, além do tempo consumido pela comunicação USB.
- STOP não interrompe à força uma transferência USB bloqueada; ele sinaliza o encerramento após a operação atual.
- O simulador mantém seu comportamento anterior.

## Teste recomendado

1. Execute `cargo check` e `cargo run --release`.
2. Ative **Use Tektronix TBS1062** e selecione CH1.
3. Pressione RUN e confirme que a forma de onda e o horário de aquisição são atualizados repetidamente.
4. Pressione STOP e confirme que a atualização cessa após no máximo a transferência em andamento.
5. Pressione SINGLE e confirme que chega um registro e a tela permanece congelada.
6. Repita com CH2.

A compilação desta Stage 3 não foi executada neste ambiente, pois não há `cargo`/`rustc` instalado. Validar com `cargo check` no Windows antes do teste físico.
