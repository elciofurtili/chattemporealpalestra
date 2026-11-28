(() => {
  const {
    escapeHtml,
    formatTime,
    getCodeFromPath,
    wsUrl,
    setStatusPill,
    createReconnectingSocket,
  } = window.PalestraQA;

  const code = getCodeFromPath();
  const roomBadge = document.getElementById("room-code-badge");
  const roomTitle = document.getElementById("room-title");
  const wsStatus = document.getElementById("ws-status");
  const queueInfo = document.getElementById("room-queue-info");

  const spectatorMain = document.getElementById("spectator-main");
  const closedBanner = document.getElementById("closed-banner");
  const closedReason = document.getElementById("closed-reason");

  const form = document.getElementById("question-form");
  const authorInput = document.getElementById("author-name");
  const textInput = document.getElementById("question-text");
  const charCount = document.getElementById("char-count");
  const showNameInput = document.getElementById("show-name");
  const showNameHint = document.getElementById("show-name-hint");
  const formError = document.getElementById("form-error");
  const formSuccess = document.getElementById("form-success");
  const submitBtn = document.getElementById("submit-btn");

  const myCount = document.getElementById("my-count");
  const myList = document.getElementById("my-questions-list");

  roomBadge.textContent = code || "---";
  document.title = `Sala ${code} — Espectador`;

  const tokenStorageKey = `spectator_token:${code}`;
  let clientToken = sessionStorage.getItem(tokenStorageKey);
  if (!clientToken) {
    clientToken =
      (crypto.randomUUID && crypto.randomUUID()) ||
      `${Date.now()}-${Math.random().toString(36).slice(2, 10)}`;
    sessionStorage.setItem(tokenStorageKey, clientToken);
  }

  const savedName = sessionStorage.getItem(`spectator_name:${code}`);
  if (savedName) {
    authorInput.value = savedName;
  }

  let roomClosed = false;

  function updateShowNameHint() {
    if (showNameInput.checked) {
      showNameHint.textContent =
        "Marcado: seu nome aparecerá no telão caso sua pergunta seja aberta.";
    } else {
      showNameHint.textContent =
        "Desmarcado: sua pergunta aparecerá como Anônimo no telão público.";
    }
  }

  showNameInput.addEventListener("change", updateShowNameHint);
  updateShowNameHint();

  textInput.addEventListener("input", () => {
    charCount.textContent = `${textInput.value.length} / 600`;
  });

  function showAlert(el, msg) {
    el.textContent = msg;
    el.classList.remove("hidden");
  }

  function clearAlerts() {
    formError.classList.add("hidden");
    formSuccess.classList.add("hidden");
  }

  function showClosed(reason) {
    roomClosed = true;
    wsClient.stop();
    setStatusPill(wsStatus, "error", "Encerrada");
    spectatorMain.classList.add("hidden");
    closedReason.textContent = reason;
    closedBanner.classList.remove("hidden");
  }

  function renderState(state) {
    roomBadge.textContent = state.code;
    roomTitle.textContent = state.title;
    queueInfo.textContent = `${state.pending_count} ${
      state.pending_count === 1 ? "pergunta na fila" : "perguntas na fila"
    }`;

    const questions = state.my_questions || [];
    myCount.textContent = String(questions.length);

    if (questions.length === 0) {
      myList.innerHTML =
        '<div class="empty-state">Você ainda não enviou perguntas nesta palestra.</div>';
      return;
    }

    myList.innerHTML = questions
      .map((q) => {
        let statusBadge = "";
        if (q.status === "active") {
          statusBadge = '<span class="badge badge-success">No telão agora!</span>';
        } else if (q.status === "completed") {
          statusBadge = '<span class="badge badge-muted">Respondida</span>';
        } else {
          const pos = q.queue_position ? ` (#${q.queue_position})` : "";
          statusBadge = `<span class="badge badge-warning">Na fila${pos}</span>`;
        }

        const visibilityBadge = q.show_name
          ? '<span class="badge badge-primary">Nome visível no telão</span>'
          : '<span class="badge badge-muted">Anônimo no telão</span>';

        return `
          <article class="question-card ${q.status === "active" ? "active-stage" : ""}">
            <div class="question-meta">
              <div>
                <span class="question-author">${escapeHtml(q.author_name)}</span>
                <span style="color: var(--text-muted); margin-left: 6px;">${formatTime(q.created_at)}</span>
              </div>
              <div class="action-group">
                ${visibilityBadge}
                ${statusBadge}
              </div>
            </div>
            <p class="question-text">${escapeHtml(q.text)}</p>
          </article>
        `;
      })
      .join("");
  }

  const wsClient = createReconnectingSocket({
    buildUrl: () =>
      wsUrl(`/ws/spectator/${encodeURIComponent(code)}?token=${encodeURIComponent(clientToken)}`),
    shouldStop: () => roomClosed,
    onStatus: (state, label) => setStatusPill(wsStatus, state, label),
    onMessage: (msg) => {
      switch (msg.type) {
        case "state":
          renderState(msg.data);
          break;
        case "question_accepted":
          textInput.value = "";
          charCount.textContent = "0 / 600";
          submitBtn.disabled = false;
          showAlert(formSuccess, "Pergunta enviada em tempo real para o palestrante!");
          setTimeout(() => formSuccess.classList.add("hidden"), 3500);
          break;
        case "error":
          submitBtn.disabled = false;
          if (msg.message && msg.message.includes("não encontrada")) {
            showClosed(msg.message);
          } else {
            showAlert(formError, msg.message || "Erro ao processar solicitação.");
          }
          break;
        case "room_closed":
          showClosed(
            msg.message ||
              "A palestra foi encerrada pelo palestrante e todos os dados foram apagados."
          );
          break;
        default:
          break;
      }
    },
  });

  form.addEventListener("submit", (e) => {
    e.preventDefault();
    clearAlerts();

    const authorName = authorInput.value.trim();
    const text = textInput.value.trim();
    const showName = showNameInput.checked;

    if (!authorName) {
      showAlert(formError, "Informe seu nome para enviar a pergunta.");
      return;
    }
    if (!text) {
      showAlert(formError, "Escreva uma pergunta antes de enviar.");
      return;
    }

    sessionStorage.setItem(`spectator_name:${code}`, authorName);
    submitBtn.disabled = true;

    const sent = wsClient.send({
      type: "submit_question",
      author_name: authorName,
      text,
      show_name: showName,
    });

    if (!sent) {
      submitBtn.disabled = false;
      showAlert(formError, "Conexão em tempo real indisponível. Aguarde a reconexão.");
    }
  });
})();
