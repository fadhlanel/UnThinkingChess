(() => {
  "use strict";

  const PIECE_RE = /^([wb])([pnbrqk])$/;
  const SQ_RE = /^square-([1-8])([1-8])$/;
  const FILES = "abcdefgh";
  const api = typeof browser !== "undefined" ? browser : chrome;

  const HOST = location.hostname.toLowerCase();
  const SITE = HOST.includes("lichess.org")
    ? "Lichess"
    : HOST.includes("duolingo.com")
    ? "Duolingo"
    : "Chess.com";

  let port = null;
  let lastKey = "";
  let lastSent = 0;
  let lastPing = 0;
  let lastHref = location.href;
  let skipStreak = 0;
  let lastDuoGrid = null;
  let lastDuoTurn = null;
  let wasSyncingGame = false;
  let zeroClock = null;
  let lastModCss = "";
  let observedEl = null;
  let boardObs = null;
  let syncId = 0;
  let overlay = null;
  let overlayTimer;
  let overlayBoard = null;
  let useOverlay = false;
  let lastBadge = null;
  let burstStart = -Infinity;
  let frame = 0;
  let auto = null;
  const playTab = SITE === "Duolingo" ? null : crypto.getRandomValues(new Uint32Array(4)).join("-");
  let cancelled = false;

  function stopPlay() {
    if (auto) cancelled = true;
    clearInterval(auto?.timer);
    auto = null;
  }

  function applyControl(id, config, moves) {
    if (id !== syncId || !playTab || document.hidden || !overlayBoard || cancelled) return;
    if (!config?.enabled) {
      stopPlay();
      cancelled = false;
      return;
    }
    if (!auto) {
      auto = { board:observedEl, flipped:overlayBoard.flipped, timer:setInterval(syncNow, 50) };
      lastKey = "";
    }
    const changed = auto.delay !== config.delay * 100 || auto.adaptive !== config.adaptive;
    auto.rank = config.rank;
    auto.delay = config.delay * 100;
    auto.adaptive = config.adaptive;
    if (changed) {
      auto.pending = false;
      lastKey = "";
      return;
    }
    if (Date.now() - lastSent > 1500) return stopPlay();
    playReply(id, moves);
  }

  document.addEventListener("keydown", e => {
    if (auto && e.key === "Escape") stopPlay();
  }, true);
  document.addEventListener("pointerdown", e => {
    if (auto && e.isTrusted && e.composedPath().includes(auto.board)) stopPlay();
  }, true);

  function press(point) {
    const { target, clientX, clientY } = point;
    const init = { clientX, clientY, view:window, bubbles:true, composed:true, cancelable:true, detail:1 };
    for (const type of ["pointerdown","mousedown","pointerup","mouseup","click"]) {
      const EventType = type.startsWith("pointer") ? PointerEvent : MouseEvent;
      target.dispatchEvent(new EventType(type, { ...init, buttons:type.endsWith("down") ? 1 : 0,
        pointerId:1, isPrimary:true, pointerType:"mouse" }));
    }
  }

  function squarePoint(board, rect, square, flipped) {
    const file = FILES.indexOf(square[0]), rank = Number(square[1]) - 1;
    const clientX = rect.left + ((flipped ? 7-file : file) + .5) * rect.width / 8;
    const clientY = rect.top + ((flipped ? rank : 7-rank) + .5) * rect.height / 8;
    let target = document.elementFromPoint(clientX, clientY);
    if (!board.contains(target)) return null;
    if (target === board && board.shadowRoot) target = board.shadowRoot.elementFromPoint(clientX, clientY);
    return target && { target, clientX, clientY };
  }

  function promote() {
    const piece = auto.promotion;
    const role = { q:"queen", r:"rook", b:"bishop", n:"knight" }[piece];
    const root = auto.board.shadowRoot || auto.board;
    const choice = SITE === "Lichess"
      ? auto.board.closest(".cg-wrap")?.querySelector(".promotion-choice piece." + role)
      : root.querySelector(".promotion-piece." + (auto.flipped ? "b" : "w") + piece);
    if (!choice) return;
    const r = choice.getBoundingClientRect();
    const clientX = r.left + r.width/2, clientY = r.top + r.height/2;
    const target = choice.getRootNode().elementFromPoint(clientX, clientY);
    if (!choice.contains(target)) return;
    auto.promotion = null;
    press({target, clientX, clientY});
  }

  function preparePlay(s) {
    if (s.gameResult) return stopPlay();
    if (auto.board !== observedEl || auto.flipped !== overlayBoard?.flipped) return stopPlay();
    const now = performance.now();
    const clock = s.players.you.clock;
    const seconds = clock ? clock.replace(",", ".").split(":").reduce((n,v) => n*60 + Number(v), 0) : Infinity;
    // Allow at most 5% of our remaining time for this move. Avoid restarting
    // the engine on every clock tick by using fixed search budgets.
    auto.wait = Math.max(100, Math.min(auto.delay, auto.adaptive ? seconds * 50 : Infinity));
    s.playMs = auto.wait <= 300 ? 60 : auto.wait <= 800 ? 160 : 450;
    if (auto.fen !== s.fen) {
      auto.fen = s.fen;
      auto.since = now;
    }
    auto.request = s;
    auto.pending = true;
    if (auto.sent) {
      if (auto.promotion) promote();
      const [placement, turn] = s.fen.split(" ");
      if (placement === auto.sent || (turn === s.myColor && !s.lastMove)) {
        if (now - auto.sentAt > 1800) stopPlay();
        return;
      }
      auto.sent = auto.promotion = null;
    }
  }

  function playReply(id, moves) {
    const s = auto?.request;
    if (!s || s.id !== id || id !== syncId || document.hidden || !overlayBoard) return;
    auto.pending = false;
    if (moves === "paused" || moves === "ended") return stopPlay();
    if (moves === undefined) return stopPlay();
    if (auto.sent || !Array.isArray(moves) || s.gameReason || s.fen.split(" ")[1] !== s.myColor) return;
    const move = moves[auto.rank - 1] || moves[0];
    if (!/^[a-h][1-8][a-h][1-8][qrbn]?$/.test(move)) return stopPlay();
    if (performance.now() - auto.since < auto.wait) return;
    // Re-read immediately before input. A move, clock flag or modal may have
    // arrived while the analysis or delay was pending.
    const live = readState();
    if (location.href !== lastHref || observedEl !== auto.board || live?.sync?.fen !== s.fen ||
        live.sync.myColor !== s.myColor || live.sync.coachBlocked) return;
    const placement = s.fen.split(" ")[0];
    const players = readPlayers();
    const result = readResult(s.myColor, players, s.gameId, placement, live.boardRoot);
    if (result.gameResult || result.gameReason || (players.you.clock && !/[1-9]/.test(players.you.clock))) return;
    const root = live.boardRoot || auto.board;
    if (root.querySelector(".dragging, .promotion-piece, piece.anim")) return;
    const from = squarePoint(auto.board, live.rect, move, auto.flipped);
    if (!from || !squarePoint(auto.board, live.rect, move.slice(2), auto.flipped)) return stopPlay();
    auto.sent = placement;
    auto.sentAt = performance.now();
    auto.promotion = move[4];
    press(from);
    // Selecting a piece may replace the destination with a legal-move marker.
    const to = squarePoint(auto.board, live.rect, move.slice(2), auto.flipped);
    if (to) press(to);
    else stopPlay();
  }

  function clearOverlay() {
    clearTimeout(overlayTimer);
    cancelAnimationFrame(frame);
    overlay?.remove();
    overlay = null;
  }

  function forgetBoard() {
    zeroClock = null;
    overlayBoard = null;
    lastKey = "";
    clearOverlay();
  }

  // Only the Linux app returns arrows. Draw in board units, independent of the
  // desktop compositor, browser zoom, and the monitor's screen coordinates.
  function showOverlay(id, arrows, badge) {
    if (id !== syncId || !overlayBoard || document.hidden) return;
    useOverlay = Array.isArray(arrows);
    if (!/^[a-h][1-8]$/.test(badge?.square) || !Number.isInteger(badge?.color)
        || typeof badge?.symbol !== "string") badge = null;
    if (!useOverlay || (!arrows.length && !badge)) return clearOverlay();
    const { rect, flipped } = overlayBoard;
    const size = Math.round(rect.width * (window.devicePixelRatio || 1));
    if (size < 1 || size > 8192) return clearOverlay();
    if (!overlay) {
      overlay = document.createElement("canvas");
      overlay.setAttribute("aria-hidden", "true");
      overlay.style.cssText = "all:initial;position:fixed;pointer-events:none!important;z-index:2147483647";
      document.documentElement.appendChild(overlay);
    }
    const key = JSON.stringify([size, flipped, arrows, badge]);
    Object.assign(overlay.style, {
      left: rect.left + "px", top: rect.top + "px", width: rect.width + "px", height: rect.height + "px",
    });
    clearTimeout(overlayTimer);
    overlayTimer = setTimeout(clearOverlay, 1600);
    if (overlay.drawn === key) return;
    cancelAnimationFrame(frame);
    overlay.drawn = key;
    overlay.width = overlay.height = size;
    const ctx = overlay.getContext("2d");
    const center = (sq) => {
      const x = FILES.indexOf(sq[0]) + 0.5, y = 8.5 - Number(sq[1]);
      return flipped ? [8 - x, 8 - y] : [x, y];
    };
    ctx.scale(size / 8, size / 8);
    if (badge && badge.id !== lastBadge) {
      lastBadge = badge.id;
      burstStart = badge.kind === "brilliant" && !matchMedia("(prefers-reduced-motion: reduce)").matches
        ? performance.now() : -Infinity;
    }
    function paint() {
      ctx.clearRect(0, 0, 8, 8);
      drawArrows(ctx, arrows, center);
      if (!badge) return;
      const [x, y] = center(badge.square);
      const t = Math.min(1, (performance.now() - burstStart) / 1400);
      ctx.save();
      ctx.translate(x + .31, y - .31);
      if (t < 1) {
        ctx.save();
        ctx.globalAlpha = (1-t)**2;
        ctx.strokeStyle = "#4bffe4";
        ctx.lineWidth = .035;
        const reach = .17 + .65 * (1 - (1-t)**3);
        ctx.beginPath();
        ctx.arc(0, 0, reach, 0, 2*Math.PI);
        ctx.stroke();
        for (let i = 0; i < 12; i++) {
          const a = i * Math.PI / 6 + t * .45, r = reach * (i%2 ? .8 : 1.15);
          const dx = r * Math.cos(a), dy = r * Math.sin(a) + .16*t*t;
          ctx.strokeStyle = i%2 ? "#fff" : "#4bffe4";
          ctx.beginPath();
          ctx.moveTo(dx-.07,dy); ctx.lineTo(dx+.07,dy);
          ctx.moveTo(dx,dy-.07); ctx.lineTo(dx,dy+.07);
          ctx.stroke();
        }
        ctx.restore();
        const scale = 1 + .45 * Math.sin(Math.min(1,3*t) * Math.PI);
        ctx.scale(scale,scale);
        frame = requestAnimationFrame(paint);
      }
      ctx.fillStyle = "#" + (badge.color & 0xffffff).toString(16).padStart(6, "0");
      ctx.beginPath();
      ctx.arc(0, 0, .17, 0, 2*Math.PI);
      ctx.shadowColor = "#0007"; ctx.shadowOffsetY = size/320;
      ctx.fill();
      ctx.shadowOffsetY = 0; ctx.shadowColor = "transparent";
      ctx.fillStyle = "white";
      ctx.textAlign = "center";
      ctx.textBaseline = "middle";
      ctx.scale(.01,.01);
      ctx.font = "bold 22px sans-serif";
      ctx.fillText(badge.symbol.slice(0, 2), 0, 1, 27);
      ctx.restore();
    }
    paint();
  }

  function drawArrows(ctx, arrows, center) {
    for (let i = Math.min(3, arrows.length) - 1; i >= 0; i--) {
      const { uci, color } = arrows[i] || {};
      if (typeof uci !== "string" || !/^[a-h][1-8][a-h][1-8][qrbn]?$/.test(uci)
          || !Number.isInteger(color) || color < 0 || color > 0xffffff) continue;
      const [x, y] = center(uci), [tx, ty] = center(uci.slice(2));
      const [w, alpha, tail, tip] = [[.115, 1, .14, .26], [.078, .92, .12, .24], [.062, .85, .10, .22]][i];
      const end = Math.hypot(tx - x, ty - y) - tip;
      if (end <= tail) continue;
      ctx.save();
      ctx.translate(x, y);
      ctx.rotate(Math.atan2(ty - y, tx - x));
      ctx.globalAlpha = alpha;
      ctx.fillStyle = "#" + color.toString(16).padStart(6, "0");
      ctx.strokeStyle = color > 0x888888 ? "#0008" : "#fff8";
      ctx.lineWidth = .016;
      ctx.beginPath();
      ctx.arc(tail, 0, w / 2, Math.PI / 2, 1.5 * Math.PI);
      ctx.lineTo(end - 2.4 * w, -w / 2);
      ctx.lineTo(end - 2.4 * w, -1.15 * w);
      ctx.lineTo(end, 0);
      ctx.lineTo(end - 2.4 * w, 1.15 * w);
      ctx.lineTo(end - 2.4 * w, w / 2);
      ctx.closePath();
      ctx.fill();
      ctx.stroke();
      ctx.restore();
    }
  }

  const MOD_SITE_KEY = SITE === "Lichess" ? "lichess" : SITE === "Duolingo" ? "duolingo" : "chess";

  function applyMods(mods) {
    if (!Array.isArray(mods)) return;
    const active = mods.filter((m) => {
      if (!m || !m.id) return false;
      const sites = String(m.sites || "").toLowerCase();
      return !sites || sites.includes(MOD_SITE_KEY);
    });
    const key = JSON.stringify(active);
    if (key === lastModCss) return;
    lastModCss = key;
    const prev = document.getElementById("unchess-mods-style");
    if (active.length === 0 && prev) prev.remove();
  }

  function ensurePort() {
    if (port) return port;
    try {
      port = api.runtime.connect({ name: "unchess" });
      port.onMessage.addListener((msg) => {
        if (msg && msg.kind === "mods_sync") applyMods(msg.mods);
        if (msg && msg.kind === "overlay") {
          applyControl(msg.id, msg.control, msg.play);
          showOverlay(msg.id, msg.overlay, msg.badge);
        }
      });
      port.onDisconnect.addListener(() => {
        if (auto) stopPlay();
        try { void api.runtime.lastError; } catch (_) {}
        forgetBoard();
        port = null;
      });
    } catch (_) {
      port = null;
    }
    return port;
  }

  function push(msg) {
    if (["tab_hidden","dom_diag","dom_sync"].includes(msg.kind)) {
      msg.playTab = playTab;
      msg.stopPlay = cancelled;
      cancelled = false;
    }
    const p = ensurePort();
    if (p) {
      try {
        p.postMessage(msg);
        return;
      } catch (_) {
        port = null;
      }
    }
    try {
      const r = api.runtime.sendMessage(msg);
      if (r) r.then((res) => {
        if (msg.kind === "dom_sync") {
          applyControl(msg.id, res?.control, res?.play);
          showOverlay(msg.id, res?.overlay, res?.badge);
        }
      }).catch(() => {});
    } catch (_) {}
  }

  function resetNavState() {
    if (auto) stopPlay();
    lastHref = location.href;
    forgetBoard();
    lastSent = 0;
    skipStreak = 0;
    if (boardObs) {
      try { boardObs.disconnect(); } catch (_) {}
      boardObs = null;
    }
    observedEl = null;
    if (port) {
      try { port.disconnect(); } catch (_) {}
      port = null;
    }
  }

  function pollMods() {
    const p = ensurePort();
    if (p) {
      try { p.postMessage({ kind: "get_mods" }); return; } catch (_) { port = null; }
    }
    try {
      api.runtime.sendMessage({ kind: "get_mods" }, (res) => {
        if (res && Array.isArray(res.mods)) applyMods(res.mods);
      });
    } catch (_) {}
  }

  function sqAlg(f, r) {
    return FILES[f - 1] + String(r);
  }

  function gridToFen(grid) {
    const rows = [];
    let count = 0;
    for (let r = 7; r >= 0; r--) {
      let line = "";
      let empty = 0;
      for (let f = 0; f < 8; f++) {
        const p = grid[r * 8 + f];
        if (!p) empty++;
        else {
          if (empty > 0) { line += empty; empty = 0; }
          line += p;
          count++;
        }
      }
      if (empty > 0) line += empty;
      rows.push(line);
    }
    return { placement: rows.join("/"), count };
  }

  function toScreenBox(rect) {
    const dpr = window.devicePixelRatio || 1;
    const vpX = typeof window.mozInnerScreenX === "number"
      ? window.mozInnerScreenX
      : window.screenX + Math.max(0, Math.round((window.outerWidth - window.innerWidth) / 2));
    const vpY = typeof window.mozInnerScreenY === "number"
      ? window.mozInnerScreenY
      : window.screenY + Math.max(0, window.outerHeight - window.innerHeight - Math.max(0, Math.round((window.outerWidth - window.innerWidth) / 2)));
    return {
      x: Math.round((vpX + rect.left) * dpr),
      y: Math.round((vpY + rect.top) * dpr),
      cell: Math.round((rect.width / 8) * dpr),
    };
  }

  function attachObserver(el) {
    if (!el || el === observedEl) return;
    if (boardObs) boardObs.disconnect();
    observedEl = el;
    boardObs = new MutationObserver(scheduleSync);
    boardObs.observe(el, {
      childList: true,
      subtree: true,
      attributes: true,
      attributeFilter: ["class", "style"],
    });
  }

  /* ---------- Chess.com reader ---------- */
  function isChessComGamePage() {
    const p = location.pathname.toLowerCase();
    const norm = p.replace(/^\/[a-z]{2}(?=\/|$)/, "") || "/";
    if (norm === "/" || norm === "/play" || norm === "/play/" ||
        norm.startsWith("/home") || norm.startsWith("/member") || norm.startsWith("/settings") ||
        norm.startsWith("/stats") || norm.startsWith("/friends") || norm.startsWith("/club") ||
        norm.startsWith("/messages") || norm.startsWith("/news") || norm.startsWith("/events") ||
        norm.startsWith("/today") || norm.startsWith("/watch") || norm.startsWith("/players")) {
      return false;
    }
    return true;
  }

  function readChessCom() {
    // Always pick the largest board container (avoids tiny decorative/sidebar .piece nodes)
    let board = null;
    let root = null;
    let pieces = [];
    let bestW = 0;
    const candidates = document.querySelectorAll("wc-chess-board, chess-board, .board");
    for (let i = 0; i < candidates.length; i++) {
      const el = candidates[i];
      const r = el.getBoundingClientRect();
      if (r.width < 260 || r.height < 260) continue;
      let sp = el.querySelectorAll(".piece");
      let rt = el;
      if (sp.length < 1 && el.shadowRoot) {
        sp = el.shadowRoot.querySelectorAll(".piece");
        rt = el.shadowRoot;
      }
      if (sp.length >= 1 && r.width > bestW) {
        bestW = r.width;
        board = el;
        root = rt;
        pieces = sp;
      }
    }
    if (!board) {
      const fb = document.querySelector("wc-chess-board, chess-board, .board");
      return { diag: { kind: "dom_diag", site: SITE, hasBoard: !!fb, piecesCount: 0 } };
    }
    attachObserver(board);
    const rect = board.getBoundingClientRect();
    // Skip brief mid-drag frames, but never stall forever
    if (skipStreak < 2 && root.querySelector(".dragging, .piece.dragging")) {
      return { skip: true };
    }
    const myColor = board.classList.contains("flipped") ? "b" : "w";
    const grid = new Array(64).fill(null);
    for (let i = 0; i < pieces.length; i++) {
      const cls = pieces[i].classList;
      let pc = null, f = 0, r = 0;
      for (let j = 0; j < cls.length; j++) {
        const pm = PIECE_RE.exec(cls[j]);
        if (pm) pc = pm[1] === "w" ? pm[2].toUpperCase() : pm[2];
        else {
          const sm = SQ_RE.exec(cls[j]);
          if (sm) { f = Number(sm[1]); r = Number(sm[2]); }
        }
      }
      if (pc && f >= 1 && f <= 8 && r >= 1 && r <= 8) grid[(r - 1) * 8 + (f - 1)] = pc;
    }
    const { placement, count } = gridToFen(grid);
    if (count < 1) {
      return { diag: { kind: "dom_diag", site: SITE, hasBoard: true, piecesCount: count } };
    }

    let clockTurn = null;
    if (document.querySelector(".clock-bottom.clock-player-turn")) clockTurn = myColor;
    else if (document.querySelector(".clock-top.clock-player-turn")) clockTurn = myColor === "w" ? "b" : "w";

    let lmTurn = null, lastMove = null;
    const hls = root.querySelectorAll(".highlight");
    const hlSq = [];
    for (let i = 0; i < hls.length; i++) {
      const cls = hls[i].classList;
      for (let j = 0; j < cls.length; j++) {
        const sm = SQ_RE.exec(cls[j]);
        if (sm) {
          const f = Number(sm[1]), r = Number(sm[2]);
          hlSq.push({ f, r, p: grid[(r - 1) * 8 + (f - 1)] });
        }
      }
    }
    const occHl = hlSq.filter((s) => s.p !== null);
    const empHl = hlSq.filter((s) => s.p === null);
    if (occHl.length === 1 && empHl.length === 1) {
      lmTurn = occHl[0].p === occHl[0].p.toUpperCase() ? "b" : "w";
      lastMove = sqAlg(empHl[0].f, empHl[0].r) + sqAlg(occHl[0].f, occHl[0].r);
    }
    // Wait up to 2 polls if clock and last-move highlight momentarily disagree, then trust clock
    if (skipStreak < 2 && clockTurn && lmTurn && clockTurn !== lmTurn) {
      return { skip: true };
    }
    let turn = clockTurn || lmTurn;
    if (!turn) {
      const moves = document.querySelectorAll("wc-simple-move-list .node, .move-list-wrapper .node, .main-line-row .node");
      turn = moves.length > 0 ? (moves.length % 2 === 1 ? "b" : "w") : "w";
    }
    const box = toScreenBox(rect);
    return {
      rect, boardRoot: root,
      sync: {
        kind: "dom_sync", site: SITE, fen: `${placement} ${turn} - - 0 1`,
        myColor, lastMove, coachBlocked: location.pathname.includes("/play/coach"), ...box,
      },
    };
  }

  /* ---------- Lichess.org reader ---------- */
  function parseTranslate(el, rect) {
    const t = el.style.transform || "";
    const m = /translate\(\s*([-\d.]+)(px|%)?\s*,\s*([-\d.]+)(px|%)?\s*\)/.exec(t);
    if (!m) {
      const er = el.getBoundingClientRect();
      return { cx: er.left - rect.left + er.width / 2, cy: er.top - rect.top + er.height / 2 };
    }
    const cell = rect.width / 8;
    const vx = m[2] === "%" ? (parseFloat(m[1]) / 100) * cell : parseFloat(m[1]);
    const vy = m[4] === "%" ? (parseFloat(m[3]) / 100) * cell : parseFloat(m[3]);
    return { cx: vx + cell / 2, cy: vy + cell / 2 };
  }

  function readLichess() {
    const board = document.querySelector("cg-board");
    if (!board) return { diag: { kind: "dom_diag", site: SITE, hasBoard: false, piecesCount: 0 } };
    attachObserver(board);
    const rect = board.getBoundingClientRect();
    if (rect.width < 260 || rect.height < 260) {
      return { diag: { kind: "dom_diag", site: SITE, hasBoard: true, piecesCount: 0 } };
    }
    // Hold previous settled position briefly during piece animations or dragging (max 1 poll for speed)
    if (skipStreak < 1 && board.querySelector("piece.dragging, piece.anim")) {
      return { skip: true };
    }
    const wrap = board.closest(".cg-wrap");
    const flipped = !!(wrap && wrap.classList.contains("orientation-black"));
    const myColor = flipped ? "b" : "w";
    const cell = rect.width / 8;
    const grid = new Array(64).fill(null);

    const kindMap = { pawn: "p", knight: "n", bishop: "b", rook: "r", queen: "q", king: "k" };
    const pieces = board.querySelectorAll("piece");
    for (let i = 0; i < pieces.length; i++) {
      const p = pieces[i];
      if (p.classList.contains("ghost") || p.classList.contains("dragging")) continue;
      const isW = p.classList.contains("white");
      const isB = p.classList.contains("black");
      if (!isW && !isB) continue;
      let k = null;
      for (const [name, ch] of Object.entries(kindMap)) {
        if (p.classList.contains(name)) { k = isW ? ch.toUpperCase() : ch; break; }
      }
      if (!k) continue;
      const { cx, cy } = parseTranslate(p, rect);
      // Verify piece is snapped to a square center (rejects brief mid-transition transforms)
      const offX = Math.abs(((cx - cell / 2) / cell) - Math.round((cx - cell / 2) / cell));
      const offY = Math.abs(((cy - cell / 2) / cell) - Math.round((cy - cell / 2) / cell));
      if (skipStreak < 1 && (offX > 0.18 || offY > 0.18)) {
        return { skip: true };
      }
      const col = Math.round((cx - cell / 2) / cell);
      const row = Math.round((cy - cell / 2) / cell);
      if (col < 0 || col > 7 || row < 0 || row > 7) continue;
      const f = flipped ? 7 - col : col;
      const r = flipped ? row : 7 - row;
      grid[r * 8 + f] = k;
    }

    const { placement, count } = gridToFen(grid);
    if (count < 1) {
      return { diag: { kind: "dom_diag", site: SITE, hasBoard: true, piecesCount: count } };
    }

    let clockTurn = null;
    if (document.querySelector(".rclock-bottom.running")) clockTurn = myColor;
    else if (document.querySelector(".rclock-top.running")) clockTurn = myColor === "w" ? "b" : "w";

    let lmTurn = null, lastMove = null;
    const lmSq = [];
    const lms = board.querySelectorAll("square.last-move");
    for (let i = 0; i < lms.length; i++) {
      const { cx, cy } = parseTranslate(lms[i], rect);
      const col = Math.round((cx - cell / 2) / cell);
      const row = Math.round((cy - cell / 2) / cell);
      if (col < 0 || col > 7 || row < 0 || row > 7) continue;
      const f = flipped ? 7 - col : col;
      const r = flipped ? row : 7 - row;
      lmSq.push({ f: f + 1, r: r + 1, p: grid[r * 8 + f] });
    }
    const occ = lmSq.filter((s) => s.p !== null);
    const emp = lmSq.filter((s) => s.p === null);
    if (occ.length === 1 && emp.length === 1) {
      lmTurn = occ[0].p === occ[0].p.toUpperCase() ? "b" : "w";
      lastMove = sqAlg(emp[0].f, emp[0].r) + sqAlg(occ[0].f, occ[0].r);
    }
    // Wait at most 1 poll if clock and last-move square disagree, then trust clock
    if (skipStreak < 1 && clockTurn && lmTurn && clockTurn !== lmTurn) {
      return { skip: true };
    }
    let turn = clockTurn || lmTurn;
    if (!turn) {
      const plies = document.querySelectorAll(".rmoves kwdb, l4x kwdb, .tview2 > move").length;
      turn = plies > 0 ? (plies % 2 === 1 ? "b" : "w") : "w";
    }
    return {
      rect,
      sync: { kind: "dom_sync", site: SITE, fen: `${placement} ${turn} - - 0 1`, myColor, lastMove, coachBlocked: false, ...toScreenBox(rect) },
    };
  }

  /* ---------- Duolingo Chess reader ---------- */
  function parseDuoPiece(label) {
    const s = (label || "").toLowerCase();
    const isW = s.includes("white");
    const isB = s.includes("black");
    if (!isW && !isB) return null;
    const kind = s.includes("pawn") ? "p"
      : s.includes("knight") ? "n"
      : s.includes("bishop") ? "b"
      : s.includes("rook") ? "r"
      : s.includes("queen") ? "q"
      : s.includes("king") ? "k"
      : null;
    if (!kind) return null;
    return isW ? kind.toUpperCase() : kind;
  }

  function readDuolingo() {
    const nodes = document.querySelectorAll('[aria-label*="white " i], [aria-label*="black " i], img[alt*="white " i], img[alt*="black " i]');
    const found = [];
    for (let i = 0; i < nodes.length; i++) {
      const el = nodes[i];
      const lbl = el.getAttribute("aria-label") || el.getAttribute("alt") || "";
      const pc = parseDuoPiece(lbl);
      if (!pc) continue;
      const r = el.getBoundingClientRect();
      if (r.width >= 18 && r.height >= 18) found.push({ pc, r, lbl });
    }
    if (found.length < 2) return { diag: { kind: "dom_diag", site: SITE, hasBoard: false, piecesCount: found.length } };

    let minX = Infinity, minY = Infinity, maxX = -Infinity, maxY = -Infinity;
    for (const it of found) {
      if (it.r.left < minX) minX = it.r.left;
      if (it.r.top < minY) minY = it.r.top;
      if (it.r.right > maxX) maxX = it.r.right;
      if (it.r.bottom > maxY) maxY = it.r.bottom;
    }
    const estCell = Math.max(24, found[0].r.width);
    const boardSize = Math.max(maxX - minX, maxY - minY, estCell * 8);
    const rect = { left: minX, top: minY, width: boardSize, height: boardSize };
    const cell = boardSize / 8;

    let wBot = 0, bBot = 0;
    for (const it of found) {
      const ry = (it.r.top + it.r.height / 2 - minY) / boardSize;
      if (ry > 0.62) { if (it.pc === it.pc.toUpperCase()) wBot++; else bBot++; }
    }
    const flipped = bBot > wBot;
    const myColor = flipped ? "b" : "w";
    const grid = new Array(64).fill(null);

    for (const it of found) {
      const sqMatch = /\b([a-h])([1-8])\b/i.exec(it.lbl);
      if (sqMatch) {
        const f = FILES.indexOf(sqMatch[1].toLowerCase());
        const r = Number(sqMatch[2]) - 1;
        grid[r * 8 + f] = it.pc;
      } else {
        const col = Math.min(7, Math.max(0, Math.floor((it.r.left + it.r.width / 2 - minX) / cell)));
        const row = Math.min(7, Math.max(0, Math.floor((it.r.top + it.r.height / 2 - minY) / cell)));
        const f = flipped ? 7 - col : col;
        const r = flipped ? row : 7 - row;
        grid[r * 8 + f] = it.pc;
      }
    }
    const { placement, count } = gridToFen(grid);
    if (count < 2) return { diag: { kind: "dom_diag", site: SITE, hasBoard: true, piecesCount: count } };

    // Infer Duolingo turn & lastMove by diffing against the previous board state
    let turn = lastDuoTurn || myColor;
    let lastMove = null;
    if (lastDuoGrid && lastDuoGrid.length === 64) {
      const fromSq = [];
      const toSq = [];
      for (let idx = 0; idx < 64; idx++) {
        if (lastDuoGrid[idx] !== grid[idx]) {
          if (lastDuoGrid[idx] && !grid[idx]) fromSq.push(idx);
          else if (grid[idx]) toSq.push(idx);
        }
      }
      if (toSq.length >= 1) {
        const dest = toSq[0];
        const movedPc = grid[dest];
        if (movedPc) {
          turn = movedPc === movedPc.toUpperCase() ? "b" : "w";
          lastDuoTurn = turn;
        }
        if (fromSq.length >= 1) {
          const src = fromSq[0];
          lastMove = sqAlg((src % 8) + 1, Math.floor(src / 8) + 1) + sqAlg((dest % 8) + 1, Math.floor(dest / 8) + 1);
        }
      }
    }
    lastDuoGrid = grid.slice();
    return {
      rect,
      sync: { kind: "dom_sync", site: SITE, fen: `${placement} ${turn} - - 0 1`, myColor, lastMove, coachBlocked: false, ...toScreenBox(rect) },
    };
  }

  // Send only a public game identifier and a normalized result.
  function gameId() {
    const path = location.pathname;
    if (SITE === "Lichess") return path.match(/^\/(?:[a-z]{2}\/)?([a-zA-Z0-9]{8})(?:[a-zA-Z0-9]{4})?(?:\/|$)/)?.[1] || "";
    return path.match(/\/(?:game|analysis\/game)\/(?:live|daily)\/(\d+)/)?.[1] || "";
  }

  function visible(el) {
    return el.getClientRects().length && !el.closest('[hidden], [aria-hidden="true"]') &&
      getComputedStyle(el).visibility !== "hidden";
  }

  // Preview only the selected format. During a game, ignore the new-game picker.
  function readTimeControl(preview = false) {
    const selected = ':is([aria-selected="true"], [aria-pressed="true"], [aria-checked="true"], .selected)';
    const picker = '#time-selector-button, .time-selector-button, .time-selector-button-button, ' +
      '[data-cy="time-selector-button"], [data-cy="time-selector-selected"], [data-cy="time-control"], ' +
      '[class*="time-selector"] ' + selected + ', [data-time-control]' + selected;
    const game = SITE === "Lichess"
      ? ".game__meta__infos .header, .game__meta__infos .setup, .round__app [data-time-control]"
      : '.game-time-control, .game-details-time-control, .game-info-component [class*="time-control"], [data-cy="game-time-control"], [data-cy="time-control"], [data-time-control]';
    for (const el of document.querySelectorAll(preview ? picker : game)) {
      if (!visible(el) || el.closest('.chat, [aria-selected="false"], [aria-pressed="false"], [aria-checked="false"]')) continue;
      if (!preview && el.closest('form, dialog, [role=dialog], [role=menu], [role=listbox], .new-game, [class*="time-selector"]')) continue;
      const raw = el.dataset.timeControl?.trim() || "";
      // PGN TimeControl stores seconds, while the visible format uses minutes.
      const pgn = raw.match(/^(\d{1,5})(?:\+(\d{1,4}))?$/);
      for (const label of [el.innerText, el.title, el.getAttribute("aria-label"), raw]) {
        if (!label) continue;
        if (label === raw && pgn && +pgn[1] >= 30) return {base:+pgn[1], increment:+(pgn[2] || 0)};
        const text = label.replace(/¼/g, "0.25").replace(/½/g, "0.5").replace(",", ".");
        const secs = text.match(/^\s*(\d{1,3})\s*(?:s(?:ec(?:ond)?s?)?|detik)\b/i);
        if (secs && +secs[1]) return {base:+secs[1], increment:0};
        const match = text.match(/(?:^|[^\d.:])(\d{1,3}(?:\.\d+)?)\s*(?:(?:m(?:in(?:ute)?s?)?|menit)?\s*[+|]\s*(\d{1,3})(?:s(?:ec(?:ond)?s?)?|detik)?\b|(?:m(?:in(?:ute)?s?)?|menit)\b)/i);
        if (match && +match[1] > 0) return {base:Math.round(+match[1] * 60), increment:+(match[2] || 0)};
      }
    }
    return null;
  }

  function parseResult(text, me) {
    const t = text.toLowerCase().replace(/[\u2013\u2014\u2212]/g, "-").replace(/\s+/g, " ").trim();
    if (/\b(?:aborted|dibatalkan)\b/.test(t)) return "aborted";
    if (/(?:½|1\/2)\s*-\s*(?:½|1\/2)|\b(?:drawn|stalemate|remis|seri)\b|(?:^|[•·]\s*|game )draw(?:$|\s+by\b|\s*[•·.!])/.test(t)) return "1/2-1/2";
    if (/\b1\s*-\s*0\b|\bwhite (?:won|wins|is victorious)|\bputih menang\b/.test(t)) return "1-0";
    if (/\b0\s*-\s*1\b|\bblack (?:won|wins|is victorious)|\bhitam menang\b/.test(t)) return "0-1";
    const left = t.match(/\b(white|black|you|(?:your )?opponent) (?:abandoned|left the game|resigned)\b|\b(putih|hitam|anda|kamu|lawan(?: anda)?) (?:meninggalkan permainan|menyerah)\b/);
    if (left) {
      const side = left[1] || left[2];
      const white = /^(white|putih)$/.test(side) || (/^(you|anda|kamu)$/.test(side) && me === "w")
        || (/opponent|lawan/.test(side) && me === "b");
      return white ? "0-1" : "1-0";
    }
    if (/\bwhite (?:ran out of time|timed? out|lost on time)\b|\bputih (?:kehabisan waktu|kalah waktu)\b/.test(t)) return "0-1";
    if (/\bblack (?:ran out of time|timed? out|lost on time)\b|\bhitam (?:kehabisan waktu|kalah waktu)\b/.test(t)) return "1-0";
    const won = /\b(?:you (?:win|won)|(?:anda|kamu) menang|victory|(?:your )?opponent (?:ran out of time|timed out)|lawan (?:anda )?kehabisan waktu)\b/.test(t);
    const lost = /\b(?:you (?:lose|lost|ran out of time|timed out)|(?:anda|kamu) (?:kalah|kehabisan waktu)|defeat)\b/.test(t);
    if (won !== lost) return won === (me === "w") ? "1-0" : "0-1";
    if (/\b(?:game over|game finished|permainan selesai)\b/.test(t)) return "finished";
    return "";
  }

  function ratingDelta(text) {
    const m = text?.replace(/[\u2212\u2013]/g, "-").match(/(?:^|[\s(]|\d{3,4})([+-])\s*(\d{1,4})(?![\d.:])/);
    if (!m) return text?.trim() === "0" ? 0 : null;
    return Number(m[1] + m[2]);
  }

  // Chess.com may render rating, signed change and trophy rank in sibling spans.
  function ratingPair(text) {
    const m = text.match(/(?:^|[^\w:])(\d{3,4})\??\s*\)?\s*\(?([+\u2212\u2013-])\s*(\d{1,4})(?![\d.:])/);
    if (!m || +m[1] < 100 || +m[1] > 4000 || +m[3] > 1000) return null;
    return { rating: +m[1], delta: m[2] === "+" ? +m[3] : -m[3] };
  }

  function moveListScore() {
    // Only accept a score on its own line, never text from chat or analysis.
    const selector = SITE === "Lichess" ? ".round__app .moves, .analyse__moves" :
      "wc-simple-move-list, wc-move-list, wc-vertical-move-list, .move-list, .move-list-wrapper, .move-list-component, [data-cy='move-list'], .play-controller-moves";
    for (const list of document.querySelectorAll(selector)) {
      if (!list.getClientRects().length) continue;
      const body = list.shadowRoot ? [...list.shadowRoot.children].map(n => n.innerText || "").join("\n") : list.innerText || "";
      const match = body.trim().match(/(?:^|\n)\s*(1\s*[-–—−]\s*0|0\s*[-–—−]\s*1|(?:½|1\/2)\s*[-–—−]\s*(?:½|1\/2))\s*$/m);
      if (match) return parseResult(match[1]);
    }
    return "";
  }

  function readResult(me, players, game, placement, board) {
    const selector = SITE === "Lichess"
      ? ".round__app .result-wrap, .round__app .result, .round__app .status, .analyse__moves .result, .analyse__moves .status"
      : "[class*='game-over-header'], [data-cy='game-over-modal'], .game-over-modal, .game-over-modal-content, .game-over-modal-component, .move-list-result, [data-cy='game-result'], wc-simple-move-list [class*='result'], .move-list-wrapper [class*='result']";
    const parts = [];
    for (const el of document.querySelectorAll(selector)) {
      if (!el.getClientRects().length) continue;
      parts.push(el.innerText || "");
    }
    if (SITE === "Chess.com") {
      // Result markers can survive dismissal of the game-over dialog.
      for (const marker of board?.querySelectorAll(".effect, [data-game-result]") || []) {
        if (!marker.getClientRects().length) continue;
        const label = [marker.className, marker.title, marker.getAttribute("aria-label"), marker.dataset.gameResult].join(" ");
        if (/\brepetition\b/i.test(label)) { parts.push("Draw by repetition"); continue; }
        const cause = /\babandon(?:ed|ment)?\b/i.test(label) ? "abandoned the game" :
          /\bresign(?:ed|ation)?\b/i.test(label) ? "resigned" :
          /\btime[ -]?out\b/i.test(label) ? "timed out" : "";
        if (!cause) continue;
        const sq = label.match(/\bsquare-[1-8][1-8]\b/)?.[0];
        const color = sq && board.querySelector(".piece.wk."+sq) ? "White" :
          sq && board.querySelector(".piece.bk."+sq) ? "Black" : "";
        parts.push(color ? color+" "+cause : cause);
      }
      for (const dialog of document.querySelectorAll('[role="dialog"], dialog[open], wc-game-over-modal, [class*="game-aborted"], [data-cy="game-aborted"], [class*="modal-title"], [class*="modal-header"]')) {
        if (!dialog.getClientRects().length) continue;
        const body = dialog.innerText || "";
        if (/\b(?:you (?:won|lost)|game (?:abandoned|over|aborted)|aborted the game|anda (?:menang|kalah)|permainan (?:ditinggalkan|dibatalkan))\b/i.test(body)) parts.push(body);
      }
    }
    const text = parts.join(" ").toLowerCase().replace(/\s+/g, " ").trim();
    // A separate status line can give the reason while the header supplies
    // the score. Prefer an explicit draw (including timeout vs. no material).
    const scores = parts.map(t => parseResult(t, me));
    // The move list can show a draw for a cancelled game.
    if (scores.includes("aborted")) {
      zeroClock = null;
      return { gameResult: "aborted", gameReason: "", clockInferred: false };
    }
    let score = scores.includes("1/2-1/2") ? "1/2-1/2" :
      moveListScore() || scores.find(s => s && s !== "finished") || parseResult(text, me);
    const zero = p => /^0+:00(?::00)?(?:[.,]0+)?$/.test(p.clock);
    const singleZero = zero(players.you) !== zero(players.opponent);
    const other = zero(players.you) ? players.opponent : players.you;
    const losingColor = zero(players.you) === (me === "w") ? "w" : "b";
    const timeoutScore = losingColor === "w" ? "0-1" : "1-0";
    // Only infer a flag if both clocks and the board have settled. Increments
    // and lag compensation can briefly display a zero during a live game.
    const key = [game, placement, me, losingColor, other.clock].join("|");
    if (!singleZero || !other.clock || score) zeroClock = null;
    else if (zeroClock?.key !== key) zeroClock = { key, since: Date.now() };
    const timed = /\b(?:time[ -]?out|timed out|on time|ran out of time|out of time|time (?:expired|forfeit)|kehabisan waktu|waktu (?:telah )?habis|kalah waktu|menang waktu)\b/.test(text);
    const repeated = /\b(?:repetition|repetisi|pengulangan|perulangan)\b/.test(text);
    let reason = "", clockInferred = false;
    const abandoned = /\b(?:game (?:was )?abandoned|abandoned (?:the )?game|left the game|(?:white|black|you|opponent) abandoned|permainan ditinggalkan|meninggalkan permainan)\b/.test(text);
    if (abandoned) {
      reason = "abandoned";
      score ||= "finished";
    } else if (repeated && (!score || score === "finished" || score === "1/2-1/2") &&
        (score || /\b(?:threefold|fivefold|three times|tiga kali)\b/.test(text)) && !/\b(?:claim|klaim)\b/.test(text)) {
      score = "1/2-1/2";
      reason = "repetition";
    } else if (/\b(?:resigned|resignation|menyerah)\b/.test(text)) {
      reason = "resignation";
      if (!score && /\b(?:resignation|resigned)\b/.test(text)) score = "finished";
    } else if (timed || (singleZero && (score === "1-0" || score === "0-1" || score === "finished"))) {
      reason = "timeout";
      if ((!score || score === "finished") && singleZero) {
        score = timeoutScore;
      }
    } else if (zeroClock && Date.now() - zeroClock.since >= 2000) {
      score = timeoutScore;
      reason = "timeout";
      clockInferred = true;
    } else if (!score && singleZero) {
      // Zero can be transient while the server applies lag compensation.
      reason = "zero";
    }
    if (score && SITE === "Chess.com") {
      const pair = text.match(/(?:^|[^\w:])\d{3,4}\s*\(?[+\u2212\u2013-]\s*\d{1,4}\)?\s*(?:rating|peringkat|elo)\b/);
      const values = pair && ratingPair(pair[0]);
      if (values) Object.assign(players.you, values);
    }
    if (score && players.you.delta == null) {
      const changes = [...document.querySelectorAll('.game-over-modal-rating-change, .game-over-rating-change, .game-over-header-rating-change, [data-cy="game-over-rating-change"], .game-over-modal .rating-change')]
        .filter(el => el.getClientRects().length);
      if (changes.length === 1) players.you.delta = ratingDelta(changes[0].innerText);
    }
    return { gameResult: score, gameReason: reason, clockInferred };
  }

  // Scope names and ratings to the two player rows, never the chat or move list.
  function readPlayers() {
    const text = el => (el?.innerText || el?.textContent || "").replace(/\s+/g, " ").trim();
    function row(side) {
      const root = document.querySelector(
        "#board-layout-player-" + side + ", .board-layout-player-" + side +
        ", .player-" + side + ", .ruser-" + side + ", .player-component." + side +
        ', [data-cy="player-' + side + '"], [data-player-position="' + side + '"]'
      );
      const find = selectors => root?.querySelector(selectors);
      const nameEl = find('[data-cy="user-tagline-username"], .user-tagline-username, .user-username-component, .cc-user-username-component, .username, .player-name, [data-username], .user-link, a[href*="/member/"], a[href*="/@/"]');
      const ratingEl = find('[data-cy="user-tagline-rating"], .user-tagline-rating, .user-rating, .cc-user-rating-component, .player-rating, .rating, [data-rating], rating, .user-link + strong, .user-link > strong');
      const ratingText = ratingEl?.dataset.rating || root?.dataset.rating || text(ratingEl)
        || text(root).match(/\(\s*(\d{3,4})\??\s*\)/)?.[1] || "";
      const pair = ratingPair(text(root));
      const rating = Number(ratingText.match(/\b\d{3,4}\b/)?.[0]) || pair?.rating || null;
      const diff = find('.ratingdiff, .rating-diff, .rating-change, .user-tagline-rating-change, [data-rating-diff], [data-cy="rating-change"]');
      const delta = ratingDelta(diff?.dataset.ratingDiff || text(diff)) ?? ratingDelta(text(ratingEl)) ?? pair?.delta ?? null;
      const profile = nameEl?.getAttribute("href")?.match(/\/(?:member|@)\/([^/?#]+)/)?.[1];
      const name = (nameEl?.dataset.username || root?.dataset.username || profile || text(nameEl))
        .replace(/\s*\(\d{3,4}\??\)$/, "").slice(0, 48);
      const clockRoot = [...document.querySelectorAll(".clock-" + side + ", .rclock-" + side +
        ', [data-cy="clock-' + side + '"], [data-clock-position="' + side + '"]')].find(visible)
        || [...(root?.querySelectorAll(".clock, .rclock") || [])].find(visible);
      const clockEl = clockRoot?.querySelector(".clock-time-monospace, .clock-time, .time, [data-time]") || clockRoot;
      const clock = text(clockEl).replace(/\s/g, "").match(/\d{1,3}:\d{2}(?::\d{2})?(?:[.,]\d{1,3})?/)?.[0] || "";
      return { name, rating, clock, delta };
    }
    return { you: row("bottom"), opponent: row("top") };
  }

  function readState() {
    if (SITE === "Lichess") return readLichess();
    if (SITE === "Duolingo") return readDuolingo();
    return readChessCom();
  }

  function syncNow() {
    if (location.href !== lastHref) {
      resetNavState();
    }
    if (document.hidden) {
      // Never spam tab_hidden from background tabs (would hide the overlay for the active game tab)
      return;
    }
    const pingNow = Date.now();
    if (pingNow - lastPing > 500) {
      lastPing = pingNow;
      push({ kind: "tab_ping", site: SITE });
    }
    try {
      const res = readState();
      if (!res) return forgetBoard();
      if (res.skip) {
        forgetBoard();
        skipStreak++;
        return;
      }
      skipStreak = 0;
      const now = Date.now();
      if (res.diag) {
        if (auto) stopPlay();
        forgetBoard();
        if (playTab && res.diag.kind === "dom_diag") res.diag.timeControl = readTimeControl(true);
        if (res.diag.kind === "tab_hidden" || now - lastSent > (res.diag.timeControl ? 190 : 800)) {
          lastSent = now;
          push(res.diag);
        }
        return;
      }
      wasSyncingGame = true;
      const s = res.sync;
      s.gameId = gameId();
      const key = `${s.site}|${s.gameId}|${s.fen}|${s.myColor}|${s.x}|${s.y}|${s.cell}|${s.coachBlocked}`;
      if (key !== lastKey) clearOverlay();
      overlayBoard = s.coachBlocked ? null : { rect: res.rect, flipped: s.myColor === "b" };
      if (auto?.pending && key === lastKey) {
        if (now - lastSent > 1500) stopPlay();
        return;
      }
      if (key !== lastKey || now - lastSent > (auto ? 40 : useOverlay ? 190 : 390)) {
        lastKey = key;
        lastSent = now;
        s.players = readPlayers();
        if (playTab) {
          const choice = !s.gameId && !s.lastMove && readTimeControl(true);
          s.timeControl = choice || readTimeControl();
          if (choice && !s.players.you.clock && !s.players.opponent.clock) s.timePreview = true;
        }
        Object.assign(s, readResult(s.myColor, s.players, s.gameId, s.fen.split(" ")[0], res.boardRoot));
        s.id = ++syncId;
        if (auto) preparePlay(s);
        push(s);
      }
    } catch (_) {
      if (auto) stopPlay();
    }
  }

  let pending = false;
  function scheduleSync() {
    if (pending) return;
    pending = true;
    setTimeout(() => {
      pending = false;
      syncNow();
    }, 22);
  }

  document.addEventListener("visibilitychange", () => {
    if (document.hidden) {
      if (auto) stopPlay();
      forgetBoard();
      if (wasSyncingGame) {
        wasSyncingGame = false;
        push({ kind: "tab_hidden" });
      }
    } else {
      lastKey = "";
      lastSent = 0;
      syncNow();
      pollMods();
    }
  });
  window.addEventListener("focus", () => {
    lastKey = "";
    lastSent = 0;
    syncNow();
    pollMods();
  });
  window.addEventListener("pageshow", () => {
    resetNavState();
    syncNow();
    pollMods();
  });
  window.addEventListener("pagehide", () => {
    forgetBoard();
    if (wasSyncingGame) {
      wasSyncingGame = false;
      push({ kind: "tab_hidden" });
    }
  });
  window.addEventListener("beforeunload", () => {
    if (wasSyncingGame) {
      wasSyncingGame = false;
      push({ kind: "tab_hidden" });
    }
  });

  let lastMoveSync = 0;
  document.addEventListener("pointermove", () => {
    const now = Date.now();
    if (!document.hidden && now - lastMoveSync > 1200) {
      lastMoveSync = now;
      syncNow();
    }
  }, { passive: true });

  window.addEventListener("load", () => {
    resetNavState();
    syncNow();
    pollMods();
  });
  window.addEventListener("scroll", scheduleSync, { capture: true, passive: true });
  window.addEventListener("resize", scheduleSync);
  setInterval(syncNow, 220);
  setInterval(pollMods, 2500);
  syncNow();
  pollMods();
})();
