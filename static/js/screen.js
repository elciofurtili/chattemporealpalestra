(() => {
  const {
    escapeHtml,
    getCodeFromPath,
    wsUrl,
    setStatusPill,
    createReconnectingSocket,
  } = window.PalestraQA;

  const code = getCodeFromPath();
  const titleEl = document.getElementById("screen-title");
  const codeEl = document.getElementById("screen-code");
  const wsStatus = document.getElementById("ws-status");
  const stageEl = document.getElementById("screen-stage");

  codeEl.textContent = code || "---";
  document.title = `Telão ${code} — Palestra Q&A`;

  let roomClosed = false;
  let lastQuestionKey = null;

  function renderStandby(roomCode) {
    lastQuestionKey = "standby";
    stageEl.innerHTML = `
      <div class="screen-standby">
        <h2>Aguardando a próxima pergunta...</h2>
        <p>Participe acessando pelo celular com o código <strong>${escapeHtml(roomCode)}</strong>.</p>
      </div>
    `;
  }

  function renderClosed(message) {
    roomClosed = true;
    wsClient.stop();
    setStatusPill(wsStatus, "error", "Encerrada");
    stageEl.innerHTML = `
      <div class="screen-standby">
        <h2>Palestra encerrada</h2>
        <p>${escapeHtml(message)}</p>
      </div>
    `;
  }

  function renderState(state) {
    titleEl.textContent = state.title || "Palestra ao Vivo";
    codeEl.textContent = state.code || code;

    const q = state.active_question;
    if (!q) {
      if (lastQuestionKey !== "standby") {
        renderStandby(state.code || code);
      }
      return;
    }

    const renderKey = `${q.id}:${q.show_name}:${q.author_name || ""}`;
    if (lastQuestionKey === renderKey) {
      return;
    }
    lastQuestionKey = renderKey;

    const authorHtml = q.author_name
      ? `<div class="screen-author">— ${escapeHtml(q.author_name)}</div>`
      : '<div class="screen-author anonymous">— Participante anônimo</div>';

    stageEl.innerHTML = `
      <article class="screen-question-card">
        <span class="screen-label">Pergunta em destaque</span>
        <p class="screen-question-text">${escapeHtml(q.text)}</p>
        ${authorHtml}
      </article>
    `;
  }

  const wsClient = createReconnectingSocket({
    buildUrl: () => wsUrl(`/ws/screen/${encodeURIComponent(code)}`),
    shouldStop: () => roomClosed,
    onStatus: (state, label) => setStatusPill(wsStatus, state, label),
    onMessage: (msg) => {
      switch (msg.type) {
        case "state":
          renderState(msg.data);
          break;
        case "error":
          if (msg.message && msg.message.includes("não encontrada")) {
            renderClosed(msg.message);
          }
          break;
        case "room_closed":
          renderClosed(
            msg.message ||
              "A palestra foi finalizada pelo palestrante e todos os dados foram apagados."
          );
          break;
        default:
          break;
      }
    },
  });
})();
