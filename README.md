# Palestra Q&A — Sistema de Perguntas e Respostas em Tempo Real (Rust)

Aplicação web e servidor em **Rust** (Axum + Tokio + WebSockets) para Q&A em tempo real durante palestras, com armazenamento exclusivamente em memória e encerramento seguro com apagamento completo dos dados.

## Arquitetura

- **Backend e Tempo Real (`src/`)**:
  - `src/state.rs`: Armazenamento em memória (`AppState` e `Room`), controle da fila ordenada de perguntas (`pending_order`), pergunta ativa única (`active_question_id`), histórico de concluídas (`completed_order`), contadores de conexões e canal `tokio::sync::broadcast` por sala.
  - `src/protocol.rs`: DTOs e mensagens tipadas em JSON para comandos do espectador, comandos do palestrante e projeções filtradas por perfil (`SpectatorStateView`, `SpeakerStateView`, `ScreenStateView`).
  - `src/ws.rs`: Endpoints WebSocket (`/ws/spectator/{code}`, `/ws/speaker/{code}`, `/ws/screen/{code}`) com envio automático de snapshots filtrados por perfil e propagação instantânea do evento `room_closed`.
  - `src/routes.rs`: Endpoints REST para criação de sala (`POST /api/rooms`), consulta de sala (`GET /api/rooms/{code}`) e validação da chave do palestrante (`POST /api/rooms/{code}/verify-speaker`).
  - `src/assets.rs`: Entrega os arquivos HTML, CSS e JavaScript embutidos diretamente no binário compilado (`include_str!`).

- **Interfaces Web Responsivas (`static/`)**:
  - **Início (`/`)**: Entrada por código da palestra (Espectador), criação ou acesso ao painel (Palestrante) e abertura do projetor (Telão).
  - **Espectador (`/sala/{code}`)**: Envio de nome, pergunta e opção explícita *"Exibir meu nome no telão público"*, além de acompanhamento em tempo real do status das próprias perguntas.
  - **Palestrante (`/palestrante/{code}`)**: Painel responsivo para computador e celular, com fila ordenável (`↑`, `↓`, topo e drag-and-drop), seleção de pergunta ativa, botão **Finalizar pergunta** e modal com dupla confirmação (digitação do código + checkbox) para **Finalizar palestra**.
  - **Telão Público (`/telao/{code}`)**: Dashboard de alto contraste para projetor, exibindo **somente** a pergunta aberta no momento pelo palestrante e respeitando a escolha de anonimato do espectador.

## Como compilar e executar

```bash
# Executar em modo desenvolvimento
cargo run

# Ou compilar binário otimizado
cargo build --release
./target/release/palestra-qa
```

Por padrão, o servidor escuta em `0.0.0.0:3000`. Você pode configurar via variáveis de ambiente:

```bash
HOST=0.0.0.0 PORT=8080 cargo run
```

## Testes

```bash
cargo test
```
