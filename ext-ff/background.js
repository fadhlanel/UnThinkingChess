const URLS = [
  "http://127.0.0.1:47821/unchess-local/dom",
  "http://localhost:47821/unchess-local/dom",
];
const MODS_URLS = [
  "http://127.0.0.1:47821/unchess-local/mods",
  "http://localhost:47821/unchess-local/mods",
];
const api = typeof browser !== "undefined" ? browser : chrome;

let nat = null;
function getNat() {
  if (nat) return nat;
  try {
    if (api.runtime && typeof api.runtime.connectNative === "function") {
      nat = api.runtime.connectNative("com.unchess.host");
      nat.onDisconnect.addListener(() => {
        try { void api.runtime.lastError; } catch (_) {}
        nat = null;
      });
    }
  } catch (_) {
    nat = null;
  }
  return nat;
}

async function fetchMods() {
  for (const u of MODS_URLS) {
    try {
      const r = await fetch(u, { cache: "no-store" });
      if (r.ok) {
        const data = await r.json();
        if (data && Array.isArray(data.mods)) return data.mods;
      }
    } catch (_) {}
  }
  return null;
}

async function pushModsToPort(port) {
  const mods = await fetchMods();
  if (mods === null) return;
  try {
    port.postMessage({ kind: "mods_sync", mods });
  } catch (_) {}
}

async function relay(msg) {
  if (!msg || (msg.kind !== "dom_sync" && msg.kind !== "dom_diag" && msg.kind !== "tab_hidden" && msg.kind !== "tab_ping")) return;
  const body = JSON.stringify(msg);
  // HTTP-first avoids broken stdio native-host pipes ("Native host has exited") and survives restarts seamlessly.
  for (const u of URLS) {
    try {
      const r = await fetch(u, {
        method: "POST",
        headers: { "Content-Type": "text/plain" },
        body,
        cache: "no-store",
      });
      if (r.ok) {
        // Release a fallback native host once HTTP is back, including after updates.
        if (nat) {
          try { nat.disconnect(); } catch (_) {}
          nat = null;
        }
        if (msg.kind === "dom_sync" && r.status === 200) {
          const { overlay, badge, play, control } = await r.json();
          return { overlay, badge, play, control };
        }
        return;
      }
    } catch (_) {}
  }
  const n = getNat();
  if (n) {
    try {
      n.postMessage(msg);
    } catch (_) {
      nat = null;
    }
  }
}

api.runtime.onConnect.addListener((port) => {
  if (port.name !== "unchess") return;
  const action = api.action || api.browserAction;
  const tabId = port.sender?.tab?.id;
  let playing = false;
  function setPlaying(active) {
    if (active === playing || tabId == null || !action) return;
    playing = active;
    action.setBadgeText({ tabId, text:active ? "ON" : "" })?.catch(() => {});
  }
  port.onDisconnect.addListener(() => {
    setPlaying(false);
    try { void api.runtime.lastError; } catch (_) {}
  });
  pushModsToPort(port);
  port.onMessage.addListener((msg) => {
    if (msg && msg.kind === "get_mods") {
      pushModsToPort(port);
      return;
    }
    if (msg?.kind === "dom_sync") setPlaying(!!msg.playMs);
    if (msg?.kind === "tab_hidden" || msg?.kind === "dom_diag") setPlaying(false);
    relay(msg).then((result) => {
      if (msg?.kind === "dom_sync") {
        port.postMessage({ kind: "overlay", id: msg.id, ...result });
      }
    }).catch(() => {}); // tab closed
  });
});

api.runtime.onMessage.addListener((msg, _sender, sendResponse) => {
  if (msg && msg.kind === "get_mods") {
    fetchMods().then((mods) => sendResponse({ ok: mods !== null, mods: mods || [] })).catch(() => sendResponse({ ok: false, mods: [] }));
    return true;
  }
  if (!msg || (msg.kind !== "dom_sync" && msg.kind !== "dom_diag" && msg.kind !== "tab_hidden" && msg.kind !== "tab_ping")) return false;
  relay(msg).then((result) => sendResponse({ ok: true, ...result })).catch(() => sendResponse({ ok: false }));
  return true;
});
