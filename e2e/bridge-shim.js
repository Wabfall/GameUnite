// Tauri's internals in a plain browser, for the end-to-end bridge (src-tauri/src/e2e_bridge.rs):
// commands go to the real core over HTTP, its events come back by long polling. Loaded by
// Playwright before the interface (`addInitScript`), on the page the bridge serves.
(() => {
  const callbacks = new Map();
  /** event name → [{ id, handler }] (handler: a callback id) */
  const listeners = new Map();
  let nextId = 1;
  // Events emitted before this page loaded are not for it (a reload would replay old `nav`s).
  let after = 0;
  try {
    const xhr = new XMLHttpRequest();
    xhr.open("GET", "/__e2e/seq", false);
    xhr.send();
    after = Number(xhr.responseText) || 0;
  } catch {
    // No bridge yet: nothing was emitted either.
  }
  let polling = false;

  function transformCallback(cb, once = false) {
    const id = nextId++;
    callbacks.set(id, (data) => {
      if (once) callbacks.delete(id);
      return cb && cb(data);
    });
    return id;
  }
  const runCallback = (id, data) => callbacks.get(id)?.(data);
  const unregisterCallback = (id) => callbacks.delete(id);
  const drop = (event, id) => {
    const list = listeners.get(event);
    if (list)
      listeners.set(
        event,
        list.filter((l) => l.id !== id),
      );
  };

  async function poll() {
    if (polling) return;
    polling = true;
    for (;;) {
      try {
        const r = await fetch(`/__e2e/events?after=${after}`);
        for (const e of await r.json()) {
          after = Math.max(after, e.seq);
          for (const l of listeners.get(e.event) ?? [])
            runCallback(l.handler, { event: e.event, id: l.id, payload: e.payload });
        }
      } catch {
        // The core is gone (end of the test) or restarting: try again a bit later.
        await new Promise((r) => setTimeout(r, 250));
      }
    }
  }

  /** An event for this page alone (the gallery): the core's go to every page it serves. */
  window.__GU_EMIT__ = (event, payload) => {
    for (const l of listeners.get(event) ?? []) runCallback(l.handler, { event, id: l.id, payload });
  };

  const post = (path, body) =>
    fetch(path, { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify(body) });

  async function invoke(cmd, args = {}) {
    if (cmd === "plugin:event|listen") {
      const id = nextId++;
      listeners.set(args.event, [...(listeners.get(args.event) ?? []), { id, handler: args.handler }]);
      await post("/__e2e/listen", { event: args.event });
      void poll();
      return id;
    }
    if (cmd === "plugin:event|unlisten") {
      drop(args.event, args.eventId);
      return null;
    }
    // The real window stays hidden: showing it or going full screen means nothing here.
    if (cmd.startsWith("plugin:window|")) return cmd.endsWith("|is_fullscreen") ? false : null;
    const r = await post("/__e2e/invoke", {
      cmd,
      args: args instanceof ArrayBuffer || ArrayBuffer.isView(args) ? {} : args,
    });
    const type = r.headers.get("content-type") ?? "";
    if (!r.ok) throw type.includes("json") ? await r.json() : await r.text();
    return type.includes("json") ? r.json() : r.arrayBuffer();
  }

  window.__TAURI_INTERNALS__ = {
    invoke,
    transformCallback,
    runCallback,
    unregisterCallback,
    callbacks,
    convertFileSrc: (path, protocol = "asset") => `/${protocol}/${encodeURIComponent(path)}`,
    metadata: { currentWindow: { label: "main" }, currentWebview: { windowLabel: "main", label: "main" } },
    plugins: { path: { sep: "/", delimiter: ":" } },
  };
  window.__TAURI_EVENT_PLUGIN_INTERNALS__ = { unregisterListener: drop };
  // Media through the bridge (`gu://localhost/…` has no meaning in a browser).
  window.__GU_MEDIA_BASE__ = "/gu/";
})();
