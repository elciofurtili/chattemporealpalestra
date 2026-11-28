(() => {
  const {
    escapeHtml,
    formatTime,
    getCodeFromPath,
    wsUrl,
    setStatusPill,
    copyToClipboard,
    createReconnectingSocket,
  } = window.PalestraQA;

  const code = getCodeFromPath();
  const roomBadge = document.getElementById("room-code-badge");
  const roomTitle = document.getElementById("room-title");
  const connStats = document.getElementById("conn-stats");
  const wsStatus = document.getElementById("ws-status");

  const authGate = document.getElementById("auth-gate");
  const authRoomCode = document.getElementById("auth-room-code");
  const authForm = document.getElementById("auth-form");
  const authKeyInput = document.getElementById("auth-key-input");
  const authError = document.getElementById("auth-error");

  const closedBanner = document.getElementById("closed-banner");
  const closedReason = document.getElementById("closed-reason");
  const speakerMain = document.getElementById("speaker-main");
  const speakerError = document.getElementById("speaker-error");

  const activeBadge = document.getElementById("active-badge");
  const activeContainer = document.getElementById("active-question-container");
  const pendingList = document.getElementById("pending-list");
  const completedList = document.getElementById("completed-list");
  const activateNextBtn = document.getElementById("activate-next-btn");
  const pendingCountTab = document.getElementById("pending-count-tab");
  const completedCountTab = document.getElementById("completed-count-tab");
  const completedCountBadge = document.getElementById("completed-count-badge");

  const pendingPanel = document.getElementById("pending-panel");
  const completedPanel = document.getElementById("completed-panel");
  const panelTabBtns = document.querySelectorAll("[data-panel-tab]");

  const copySpectatorBtn = document.getElementById("copy-spectator-btn");
  const openScreenBtn = document.getElementById("open-screen-btn");
  const copyKeyBtn = document.getElementById("copy-key-btn");
  const endLectureBtn = document.getElementById("end-lecture-btn");

  const endModalBackdrop = document.getElementById("end-modal-backdrop");
  const confirmCodeExpected = document.getElementById("confirm-code-expected");
  const confirmCodeInput = document.getElementById("confirm-code-input");
  const confirmCheckbox = document.getElementById("confirm-checkbox");
  const confirmModalError = document.getElementById("confirm-modal-error");
  const cancelEndBtn = document.getElementById("cancel-end-btn");
  const confirmEndBtn = document.getElementById("confirm-end-btn");
  const toastEl = document.getElementById("toast");

  roomBadge.textContent = code || "---";
  authRoomCode.textContent = code;
  confirmCodeExpected.textContent = code;
  document.title = `Palestrante (${code}) — Palestra Q&A`;

  const keyStorageKey = `speaker_key:${code}`;
  const urlParams = new URLSearchParams(window.location.search);
  const urlKey = urlParams.get("key");
  if (urlKey) {
    sessionStorage.setItem(keyStorageKey, urlKey.trim());
    window.history.replaceState({}, "", window.location.pathname);
  }

  let speakerKey = sessionStorage.getItem(keyStorageKey) || "";
  let wsClient = null;
  let roomClosed = false;
  let latestState = null;
  let activeMobileTab = "pending";
  let draggedQuestionId = null;

  function showToast(message) {
    toastEl.textContent = message;
    toastEl.classList.remove("hidden");
    setTimeout(() => toastEl.classList.add("hidden"), 2600);
  }

  function showSpeakerError(msg) {
    speakerError.textContent = msg;
    speakerError.classList.remove("hidden");
    setTimeout(() => speakerError.classList.add("hidden"), 4500);
  }

  function applyMobileTabs() {
    panelTabBtns.forEach((btn) => {
      btn.classList.toggle("active", btn.dataset.panelTab === activeMobileTab);
    });
    pendingPanel.classList.toggle("mobile-panel-hidden", activeMobileTab !== "pending");
    completedPanel.classList.toggle("mobile-panel-hidden", activeMobileTab !== "completed");
  }

  panelTabBtns.forEach((btn) => {
    btn.addEventListener("click", () => {
      activeMobileTab = btn.dataset.panelTab;
      applyMobileTabs();
    });
  });
  applyMobileTabs();

  function sendCommand(payload) {
    if (!wsClient || !wsClient.send(payload)) {
      showSpeakerError("Sem conexão ativa com o servidor. Aguarde a reconexão.");
    }
  }

  function renderActiveQuestion(state) {
    const q = state.active_question;
    const hasPending = (state.pending_questions || []).length > 0;

    if (!q) {
      activeBadge.className = "badge badge-muted";
      activeBadge.textContent = "Nenhuma aberta";
      activeContainer.innerHTML = `
        <div class="empty-state">
          <p style="margin: 0 0 10px;">
            Nenhuma pergunta está sendo exibida no telão agora.
          </p>
          ${
            hasPending
              ? '<button type="button" id="empty-open-next" class="btn btn-primary">Abrir próxima pergunta da fila</button>'
              : "<span>Aguardando perguntas dos espectadores.</span>"
          }
        </div>
      `;
      const btn = document.getElementById("empty-open-next");
      if (btn) {
        btn.addEventListener("click", () => sendCommand({ type: "activate_next" }));
      }
      return;
    }

    activeBadge.className = "badge badge-success";
    activeBadge.textContent = "No telão agora";

    const visBadge = q.show_name
      ? '<span class="badge badge-primary">Nome visível no telão</span>'
      : '<span class="badge badge-warning">Nome oculto no telão (Anônimo)</span>';

    activeContainer.innerHTML = `
      <article class="question-card active-stage">
        <div class="question-meta">
          <div>
            <span class="question-author">${escapeHtml(q.author_name)}</span>
            <span style="color: var(--text-muted); margin-left: 8px;">${formatTime(q.created_at)}</span>
          </div>
          ${visBadge}
        </div>
        <p class="question-text" style="font-size: 1.15rem;">${escapeHtml(q.text)}</p>
        <div class="question-actions">
          <div class="action-group">
            <button type="button" id="finish-question-btn" class="btn btn-success">
              Finalizar pergunta
            </button>
            ${
              hasPending
                ? '<button type="button" id="finish-next-btn" class="btn btn-primary">Finalizar e abrir próxima</button>'
                : ""
            }
          </div>
          <button type="button" id="return-queue-btn" class="btn btn-secondary btn-sm">
            Devolver para a fila
          </button>
        </div>
      </article>
    `;

    document
      .getElementById("finish-question-btn")
      .addEventListener("click", () => {
        sendCommand({ type: "finish_question" });
        activeMobileTab = "pending";
        applyMobileTabs();
      });

    const finishNextBtn = document.getElementById("finish-next-btn");
    if (finishNextBtn) {
      finishNextBtn.addEventListener("click", () => sendCommand({ type: "finish_and_next" }));
    }

    document
      .getElementById("return-queue-btn")
      .addEventListener("click", () => sendCommand({ type: "return_to_queue" }));
  }

  function renderPendingQueue(state) {
    const list = state.pending_questions || [];
    pendingCountTab.textContent = String(list.length);
    activateNextBtn.classList.toggle("hidden", list.length === 0);

    if (list.length === 0) {
      pendingList.innerHTML =
        '<div class="empty-state">Nenhuma pergunta pendente na fila.</div>';
      return;
    }

    pendingList.innerHTML = list
      .map((q, index) => {
        const visBadge = q.show_name
          ? '<span class="badge badge-primary">Nome no telão</span>'
          : '<span class="badge badge-muted">Anônimo no telão</span>';

        return `
          <article class="question-card" draggable="true" data-qid="${escapeHtml(q.id)}">
            <div class="question-meta">
              <div>
                <span class="badge badge-warning" style="margin-right: 6px;">#${index + 1}</span>
                <span class="question-author">${escapeHtml(q.author_name)}</span>
                <span style="color: var(--text-muted); margin-left: 6px;">${formatTime(q.created_at)}</span>
              </div>
              ${visBadge}
            </div>
            <p class="question-text">${escapeHtml(q.text)}</p>
            <div class="question-actions">
              <button type="button" class="btn btn-primary btn-sm" data-action="activate" data-id="${escapeHtml(q.id)}">
                Responder agora
              </button>
              <div class="action-group">
                <button
                  type="button"
                  class="btn btn-secondary btn-icon"
                  title="Mover para o topo"
                  data-action="move"
                  data-dir="top"
                  data-id="${escapeHtml(q.id)}"
                  ${index === 0 ? "disabled" : ""}
                >⤒</button>
                <button
                  type="button"
                  class="btn btn-secondary btn-icon"
                  title="Subir na fila"
                  data-action="move"
                  data-dir="up"
                  data-id="${escapeHtml(q.id)}"
                  ${index === 0 ? "disabled" : ""}
                >↑</button>
                <button
                  type="button"
                  class="btn btn-secondary btn-icon"
                  title="Descer na fila"
                  data-action="move"
                  data-dir="down"
                  data-id="${escapeHtml(q.id)}"
                  ${index === list.length - 1 ? "disabled" : ""}
                >↓</button>
              </div>
            </div>
          </article>
        `;
      })
      .join("");
  }

  function renderCompletedList(state) {
    const list = state.completed_questions || [];
    completedCountTab.textContent = String(list.length);
    completedCountBadge.textContent = String(list.length);

    if (list.length === 0) {
      completedList.innerHTML =
        '<div class="empty-state">Nenhuma pergunta foi concluída ainda.</div>';
      return;
    }

    completedList.innerHTML = list
      .map((q) => {
        const visBadge = q.show_name
          ? '<span class="badge badge-primary">Nome visível</span>'
          : '<span class="badge badge-muted">Anônimo</span>';

        return `
          <article class="question-card">
            <div class="question-meta">
              <div>
                <span class="question-author">${escapeHtml(q.author_name)}</span>
                <span style="color: var(--text-muted); margin-left: 6px;">
                  Concluída ${formatTime(q.answered_at || q.created_at)}
                </span>
              </div>
              ${visBadge}
            </div>
            <p class="question-text">${escapeHtml(q.text)}</p>
            <div class="question-actions">
              <button
                type="button"
                class="btn btn-secondary btn-sm"
                data-action="activate"
                data-id="${escapeHtml(q.id)}"
              >
                Reabrir no telão
              </button>
            </div>
          </article>
        `;
      })
      .join("");
  }

  function renderState(state) {
    latestState = state;
    roomBadge.textContent = state.code;
    roomTitle.textContent = state.title;
    const c = state.connections || { spectators: 0, screens: 0 };
    connStats.textContent = `${c.spectators} ${
      c.spectators === 1 ? "espectador" : "espectadores"
    } • ${c.screens} ${c.screens === 1 ? "telão" : "telões"}`;

    renderActiveQuestion(state);
    renderPendingQueue(state);
    renderCompletedList(state);
  }

  function showClosed(reason) {
    roomClosed = true;
    sessionStorage.removeItem(keyStorageKey);
    if (wsClient) wsClient.stop();
    endModalBackdrop.classList.add("hidden");
    authGate.classList.add("hidden");
    speakerMain.classList.add("hidden");
    setStatusPill(wsStatus, "error", "Encerrada");
    closedReason.textContent = reason;
    closedBanner.classList.remove("hidden");
  }

  function startSocket() {
    authGate.classList.add("hidden");
    speakerMain.classList.remove("hidden");

    if (wsClient) wsClient.stop();
    wsClient = createReconnectingSocket({
      buildUrl: () =>
        wsUrl(`/ws/speaker/${encodeURIComponent(code)}?key=${encodeURIComponent(speakerKey)}`),
      shouldStop: () => roomClosed,
      onStatus: (state, label) => setStatusPill(wsStatus, state, label),
      onMessage: (msg) => {
        switch (msg.type) {
          case "state":
            renderState(msg.data);
            break;
          case "error": {
            const text = msg.message || "Erro no servidor.";
            if (text.includes("Chave do palestrante inválida")) {
              sessionStorage.removeItem(keyStorageKey);
              speakerKey = "";
              wsClient.stop();
              speakerMain.classList.add("hidden");
              authGate.classList.remove("hidden");
              authError.textContent = text;
              authError.classList.remove("hidden");
              setStatusPill(wsStatus, "error", "Não autorizado");
            } else if (text.includes("não encontrada")) {
              showClosed(text);
            } else {
              showSpeakerError(text);
            }
            break;
          }
          case "room_closed":
            showClosed(
              msg.message ||
                "A palestra foi finalizada e todos os dados foram apagados da memória."
            );
            break;
          default:
            break;
        }
      },
    });
  }

  // Event delegation for pending & completed lists
  document.addEventListener("click", (e) => {
    const btn = e.target.closest("[data-action]");
    if (!btn) return;
    const action = btn.dataset.action;
    const id = btn.dataset.id;
    if (!id) return;

    if (action === "activate") {
      sendCommand({ type: "activate_question", question_id: id });
      window.scrollTo({ top: 0, behavior: "smooth" });
    } else if (action === "move") {
      sendCommand({
        type: "move_question",
        question_id: id,
        direction: btn.dataset.dir,
      });
    }
  });

  // Desktop drag-and-drop queue ordering
  pendingList.addEventListener("dragstart", (e) => {
    const card = e.target.closest("[data-qid]");
    if (!card) return;
    draggedQuestionId = card.dataset.qid;
    card.classList.add("dragging");
  });

  pendingList.addEventListener("dragend", (e) => {
    const card = e.target.closest("[data-qid]");
    if (card) card.classList.remove("dragging");
    draggedQuestionId = null;
  });

  pendingList.addEventListener("dragover", (e) => {
    e.preventDefault();
  });

  pendingList.addEventListener("drop", (e) => {
    e.preventDefault();
    const targetCard = e.target.closest("[data-qid]");
    if (!targetCard || !draggedQuestionId || !latestState) return;
    const targetId = targetCard.dataset.qid;
    if (targetId === draggedQuestionId) return;

    const ids = (latestState.pending_questions || []).map((q) => q.id);
    const fromIdx = ids.indexOf(draggedQuestionId);
    const toIdx = ids.indexOf(targetId);
    if (fromIdx === -1 || toIdx === -1) return;

    ids.splice(fromIdx, 1);
    ids.splice(toIdx, 0, draggedQuestionId);
    sendCommand({ type: "reorder_queue", ordered_ids: ids });
  });

  activateNextBtn.addEventListener("click", () => sendCommand({ type: "activate_next" }));

  copySpectatorBtn.addEventListener("click", async () => {
    const url = `${window.location.origin}/sala/${encodeURIComponent(code)}`;
    await copyToClipboard(url);
    showToast("Link do espectador copiado!");
  });

  openScreenBtn.addEventListener("click", () => {
    window.open(`/telao/${encodeURIComponent(code)}`, "_blank", "noopener");
  });

  copyKeyBtn.addEventListener("click", async () => {
    await copyToClipboard(speakerKey);
    showToast("Chave do palestrante copiada!");
  });

  // Double-confirmation modal for ending lecture
  function updateConfirmButtonState() {
    const typedOk = confirmCodeInput.value.trim().toUpperCase() === code;
    const checkedOk = confirmCheckbox.checked;
    confirmEndBtn.disabled = !(typedOk && checkedOk);
  }

  endLectureBtn.addEventListener("click", () => {
    confirmCodeInput.value = "";
    confirmCheckbox.checked = false;
    confirmModalError.classList.add("hidden");
    updateConfirmButtonState();
    endModalBackdrop.classList.remove("hidden");
    confirmCodeInput.focus();
  });

  cancelEndBtn.addEventListener("click", () => {
    endModalBackdrop.classList.add("hidden");
  });

  endModalBackdrop.addEventListener("click", (e) => {
    if (e.target === endModalBackdrop) {
      endModalBackdrop.classList.add("hidden");
    }
  });

  confirmCodeInput.addEventListener("input", updateConfirmButtonState);
  confirmCheckbox.addEventListener("change", updateConfirmButtonState);

  confirmEndBtn.addEventListener("click", () => {
    const typed = confirmCodeInput.value.trim().toUpperCase();
    if (typed !== code || !confirmCheckbox.checked) {
      confirmModalError.textContent = "Digite o código da sala e marque a confirmação.";
      confirmModalError.classList.remove("hidden");
      return;
    }
    sendCommand({ type: "close_room", confirm_code: typed });
  });

  // Auth form if key wasn't cached yet
  authForm.addEventListener("submit", async (e) => {
    e.preventDefault();
    authError.classList.add("hidden");
    const candidate = authKeyInput.value.trim();
    if (!candidate) return;

    try {
      const res = await fetch(`/api/rooms/${encodeURIComponent(code)}/verify-speaker`, {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ speaker_key: candidate }),
      });
      const data = await res.json().catch(() => ({}));
      if (!res.ok || !data.valid) {
        throw new Error(data.error || "Chave inválida.");
      }
      speakerKey = candidate;
      sessionStorage.setItem(keyStorageKey, speakerKey);
      startSocket();
    } catch (err) {
      authError.textContent = err.message;
      authError.classList.remove("hidden");
    }
  });

  // Boot
  (async () => {
    try {
      const infoRes = await fetch(`/api/rooms/${encodeURIComponent(code)}`);
      if (!infoRes.ok) {
        showClosed("Esta sala não existe ou já foi encerrada.");
        return;
      }
    } catch {
      // Let WS handle reconnect if temporary network issue
    }

    if (speakerKey) {
      startSocket();
    } else {
      authGate.classList.remove("hidden");
      setStatusPill(wsStatus, "connecting", "Aguardando chave");
    }
  })();
})();
