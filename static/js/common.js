window.PalestraQA = (() => {
  function escapeHtml(value) {
    return String(value ?? "")
      .replace(/&/g, "&amp;")
      .replace(/</g, "&lt;")
      .replace(/>/g, "&gt;")
      .replace(/"/g, "&quot;")
      .replace(/'/g, "&#39;");
  }

  function formatTime(isoString) {
    if (!isoString) return "";
    const date = new Date(isoString);
    if (Number.isNaN(date.getTime())) return "";
    return date.toLocaleTimeString("pt-BR", {
      hour: "2-digit",
      minute: "2-digit",
    });
  }

  function getCodeFromPath() {
    const parts = window.location.pathname.split("/").filter(Boolean);
    const last = parts[parts.length - 1] || "";
    return decodeURIComponent(last).trim().toUpperCase();
  }

  function wsUrl(pathWithQuery) {
    const proto = window.location.protocol === "https:" ? "wss:" : "ws:";
    return `${proto}//${window.location.host}${pathWithQuery}`;
  }

  function setStatusPill(el, state, text) {
    if (!el) return;
    el.classList.remove("connected", "error");
    if (state === "connected") el.classList.add("connected");
    if (state === "error") el.classList.add("error");
    const label = el.querySelector(".status-text");
    if (label) label.textContent = text;
  }

  async function copyToClipboard(text) {
    if (navigator.clipboard && navigator.clipboard.writeText) {
      await navigator.clipboard.writeText(text);
      return true;
    }
    const ta = document.createElement("textarea");
    ta.value = text;
    ta.style.position = "fixed";
    ta.style.opacity = "0";
    document.body.appendChild(ta);
    ta.focus();
    ta.select();
    const ok = document.execCommand("copy");
    document.body.removeChild(ta);
    return ok;
  }

  function createReconnectingSocket({ buildUrl, onMessage, onStatus, shouldStop }) {
    let socket = null;
    let reconnectTimer = null;
    let pingTimer = null;
    let stopped = false;
    let attempt = 0;

    function clearTimers() {
      if (reconnectTimer) {
        clearTimeout(reconnectTimer);
        reconnectTimer = null;
      }
      if (pingTimer) {
        clearInterval(pingTimer);
        pingTimer = null;
      }
    }

    function connect() {
      if (stopped || (shouldStop && shouldStop())) return;
      clearTimers();

      onStatus?.("connecting", attempt === 0 ? "Conectando..." : "Reconectando...");
      const url = buildUrl();
      socket = new WebSocket(url);

      socket.addEventListener("open", () => {
        attempt = 0;
        onStatus?.("connected", "Ao vivo");
        pingTimer = setInterval(() => {
          if (socket && socket.readyState === WebSocket.OPEN) {
            socket.send(JSON.stringify({ type: "ping" }));
          }
        }, 25000);
      });

      socket.addEventListener("message", (event) => {
        try {
          const parsed = JSON.parse(event.data);
          onMessage?.(parsed);
        } catch (err) {
          console.error("Mensagem WS inválida:", err);
        }
      });

      socket.addEventListener("close", () => {
        clearTimers();
        if (stopped || (shouldStop && shouldStop())) return;
        attempt += 1;
        const delay = Math.min(1000 * Math.pow(1.6, Math.min(attempt, 5)), 8000);
        onStatus?.("connecting", "Reconectando...");
        reconnectTimer = setTimeout(connect, delay);
      });

      socket.addEventListener("error", () => {
        onStatus?.("error", "Erro de conexão");
      });
    }

    connect();

    return {
      send(payload) {
        if (!socket || socket.readyState !== WebSocket.OPEN) {
          return false;
        }
        socket.send(JSON.stringify(payload));
        return true;
      },
      stop() {
        stopped = true;
        clearTimers();
        if (socket) {
          socket.close();
          socket = null;
        }
      },
    };
  }

  return {
    escapeHtml,
    formatTime,
    getCodeFromPath,
    wsUrl,
    setStatusPill,
    copyToClipboard,
    createReconnectingSocket,
  };
})();
