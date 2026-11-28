(() => {
  const spectatorForm = document.getElementById("spectator-join-form");
  const spectatorCode = document.getElementById("spectator-code");
  const spectatorError = document.getElementById("spectator-error");

  const createForm = document.getElementById("create-room-form");
  const roomTitle = document.getElementById("room-title");
  const customCode = document.getElementById("custom-code");
  const customKey = document.getElementById("custom-key");
  const createError = document.getElementById("create-error");

  const speakerEnterForm = document.getElementById("speaker-enter-form");
  const speakerCode = document.getElementById("speaker-code");
  const speakerKey = document.getElementById("speaker-key");
  const speakerEnterError = document.getElementById("speaker-enter-error");

  const screenForm = document.getElementById("screen-join-form");
  const screenCode = document.getElementById("screen-code");
  const screenError = document.getElementById("screen-error");

  const tabBtns = document.querySelectorAll("[data-speaker-tab]");
  tabBtns.forEach((btn) => {
    btn.addEventListener("click", () => {
      tabBtns.forEach((b) => b.classList.remove("active"));
      btn.classList.add("active");
      const mode = btn.dataset.speakerTab;
      if (mode === "create") {
        createForm.classList.remove("hidden");
        speakerEnterForm.classList.add("hidden");
      } else {
        createForm.classList.add("hidden");
        speakerEnterForm.classList.remove("hidden");
      }
    });
  });

  function showError(el, msg) {
    el.textContent = msg;
    el.classList.remove("hidden");
  }

  function hideError(el) {
    el.textContent = "";
    el.classList.add("hidden");
  }

  async function checkRoomExists(code) {
    const res = await fetch(`/api/rooms/${encodeURIComponent(code)}`);
    const data = await res.json().catch(() => ({}));
    if (!res.ok) {
      throw new Error(data.error || "Sala não encontrada.");
    }
    return data;
  }

  spectatorForm.addEventListener("submit", async (e) => {
    e.preventDefault();
    hideError(spectatorError);
    const code = spectatorCode.value.trim().toUpperCase();
    if (!code) return;

    try {
      const info = await checkRoomExists(code);
      window.location.href = `/sala/${encodeURIComponent(info.code)}`;
    } catch (err) {
      showError(spectatorError, err.message);
    }
  });

  screenForm.addEventListener("submit", async (e) => {
    e.preventDefault();
    hideError(screenError);
    const code = screenCode.value.trim().toUpperCase();
    if (!code) return;

    try {
      const info = await checkRoomExists(code);
      window.location.href = `/telao/${encodeURIComponent(info.code)}`;
    } catch (err) {
      showError(screenError, err.message);
    }
  });

  createForm.addEventListener("submit", async (e) => {
    e.preventDefault();
    hideError(createError);

    const payload = {
      title: roomTitle.value.trim() || null,
      code: customCode.value.trim().toUpperCase() || null,
      speaker_key: customKey.value.trim() || null,
    };

    try {
      const res = await fetch("/api/rooms", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify(payload),
      });
      const data = await res.json().catch(() => ({}));
      if (!res.ok) {
        throw new Error(data.error || "Não foi possível criar a sala.");
      }

      sessionStorage.setItem(`speaker_key:${data.code}`, data.speaker_key);
      window.location.href = `/palestrante/${encodeURIComponent(data.code)}`;
    } catch (err) {
      showError(createError, err.message);
    }
  });

  speakerEnterForm.addEventListener("submit", async (e) => {
    e.preventDefault();
    hideError(speakerEnterError);

    const code = speakerCode.value.trim().toUpperCase();
    const key = speakerKey.value.trim();
    if (!code || !key) return;

    try {
      const res = await fetch(`/api/rooms/${encodeURIComponent(code)}/verify-speaker`, {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ speaker_key: key }),
      });
      const data = await res.json().catch(() => ({}));
      if (!res.ok || !data.valid) {
        throw new Error(data.error || "Credenciais inválidas.");
      }

      sessionStorage.setItem(`speaker_key:${data.code}`, key);
      window.location.href = `/palestrante/${encodeURIComponent(data.code)}`;
    } catch (err) {
      showError(speakerEnterError, err.message);
    }
  });
})();
