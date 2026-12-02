// REEV browser runtime for the embedded QuickJS REPL.
// Faithful transcription of packages/core/src/browser-client/{result,selection,manifest,
// documentation,playwright,facade,index}.ts plus the setupBrowserRuntime wiring from
// tool/handlers/node-repl.ts. Type annotations stripped; #private fields become _-prefixed
// properties. Node-only dependencies route through host shims installed by Rust as
// globalThis.__reevBrowserHost:
//   list() -> JSON string (transport.list)
//   execute(browserId, generation, commandJson) -> JSON string (transport.execute;
//       response-meta merge + screenshot recording happen Rust-side)
//   assertFresh() -> throws "Browser runtime binding is stale after kernel reset" when the
//       kernel generation moved on
//   readFile(path) -> string|null, fileExists(path) -> bool (manifest/documentation loading)
//   b64decode(base64) -> Uint8Array (Buffer.from(base64, "base64"))
// The WHATWG URL dependency of selection.ts is a documented approximation below (scheme,
// host, port, path, query, hash; no userinfo/IDN/relative resolution) — it covers the
// tab/browser matching logic the reference uses it for.
(function () {
  "use strict";
  const host = globalThis.__reevBrowserHost;

  // ---------- result.ts ----------
  class BrowserCommandError extends Error {
    constructor(command, result, fallbackCode) {
      const code = (result.error && result.error.code) ?? fallbackCode;
      super((result.error && result.error.message) ?? `Browser command failed: ${code}`);
      this.name = "BrowserCommandError";
      this.code = code;
      this.command = command;
      this.result = result;
    }
  }

  function base64ToBytes(base64) {
    return host.b64decode(base64);
  }

  function expectOk(command, result) {
    if (!result.ok) {
      throw new BrowserCommandError(command, result, "browser_command_failed");
    }
    return result;
  }

  function expectPayload(command, result, value, payloadName) {
    expectOk(command, result);
    if (value === undefined) {
      throw new BrowserCommandError(
        command,
        {
          ...result,
          ok: false,
          error: { code: "execution_error", message: `Browser result missing ${payloadName}` },
        },
        "execution_error",
      );
    }
    return value;
  }

  // ---------- URL approximation for selection.ts ----------
  function parseUrlParts(value) {
    const m = /^([A-Za-z][A-Za-z0-9+.-]*):(\/\/([^/?#]*))?([^?#]*)(\?[^#]*)?(#[\s\S]*)?$/.exec(
      value,
    );
    if (!m || (!m[3] && m[1] !== "file")) throw new Error("invalid");
    const scheme = m[1].toLowerCase();
    let authority = m[3] ?? "";
    let hostname = "";
    let port = "";
    if (authority) {
      const am = /^(\[[0-9a-fA-F:]+\]|[^:]*)(?::(\d+))?$/.exec(authority);
      if (!am) throw new Error("invalid");
      hostname = am[1].toLowerCase();
      port = am[2] ?? "";
    }
    const defaultPort =
      (scheme === "http" || scheme === "ws") && port === "80"
        ? ""
        : (scheme === "https" || scheme === "wss") && port === "443"
          ? ""
          : port;
    let pathname = m[4] || (authority || scheme !== "file" ? "/" : "");
    if (authority && !m[4]) pathname = "/";
    const query = m[5] ?? "";
    const hash = m[6] ?? "";
    const hostPort = hostname + (defaultPort ? `:${defaultPort}` : "");
    const origin = authority ? `${scheme}://${hostPort}` : "null";
    const href =
      scheme === "file"
        ? `file://${authority}${pathname}${query}${hash}`
        : `${scheme}://${hostPort}${pathname}${query}${hash}`;
    return { scheme, hostname, pathname, origin, href, hash, query };
  }

  class UrlShim {
    constructor(value) {
      if (typeof value !== "string") value = String(value);
      let parts;
      try {
        parts = parseUrlParts(value);
      } catch {
        throw new TypeError(`Invalid URL: ${value}`);
      }
      this._p = parts;
    }
    get protocol() {
      return `${this._p.scheme}:`;
    }
    get hostname() {
      return this._p.hostname;
    }
    get pathname() {
      return this._p.pathname;
    }
    get origin() {
      return this._p.origin;
    }
    get href() {
      return this._p.href;
    }
    get hash() {
      return this._p.hash;
    }
    set hash(v) {
      this._p.hash = v || "";
      const base = this._p.href.split("#")[0];
      this._p.href = base + this._p.hash;
    }
    toString() {
      return this._p.href;
    }
  }
  const URLImpl = typeof globalThis.URL === "function" ? globalThis.URL : UrlShim;

  // node:net isIP — only used to exclude IPs from parent-host matching.
  function isIP(value) {
    const host =
      typeof value === "string" && value.startsWith("[") && value.endsWith("]")
        ? value.slice(1, -1)
        : value;
    if (typeof host !== "string") return 0;
    if (/^(\d{1,3})\.(\d{1,3})\.(\d{1,3})\.(\d{1,3})$/.test(host)) {
      return host.split(".").every((octet) => Number(octet) <= 255) ? 4 : 0;
    }
    if (host.includes(":") && /^[0-9a-fA-F:]+$/.test(host)) return 6;
    return 0;
  }

  // ---------- selection.ts ----------
  function isPreferredExtension(info) {
    const md = info.metadata ?? {};
    return (
      info.type === "extension" &&
      (md.preferred === "true" ||
        md.preferredInstance === "true" ||
        md.profileIsLastUsed === "true" ||
        md.profileOrdering === "0")
    );
  }

  function backendFallbackRank(info) {
    if (info.type === "iab") return 0;
    if (isPreferredExtension(info)) return 1;
    if (info.type === "extension") return 2;
    return 3;
  }

  function selectDefaultBrowser(infos) {
    return [...infos].sort(
      (left, right) => backendFallbackRank(left) - backendFallbackRank(right),
    )[0];
  }

  function parseUrl(value) {
    try {
      return new URLImpl(value);
    } catch {
      throw new Error(`Invalid browser target URL: ${value}`);
    }
  }

  function isLocalTarget(url) {
    if (url.protocol === "file:") return true;
    const host = url.hostname.toLowerCase();
    return (
      host === "localhost" ||
      host.endsWith(".localhost") ||
      host === "127.0.0.1" ||
      host === "::1" ||
      host === "[::1]"
    );
  }

  function withoutHash(url) {
    const copy = new URLImpl(url.href);
    copy.hash = "";
    return copy.href;
  }

  function urlMatchRank(target, candidate) {
    if (withoutHash(target) === withoutHash(candidate)) return 0;
    if (target.origin === candidate.origin && target.pathname === candidate.pathname) return 1;
    if (target.hostname === candidate.hostname) return 2;
    const targetHost = target.hostname.toLowerCase();
    const candidateHost = candidate.hostname.toLowerCase();

    const isParentHost = (parent, child) =>
      parent.includes(".") && isIP(parent) === 0 && child.endsWith(`.${parent}`);
    if (isParentHost(candidateHost, targetHost) || isParentHost(targetHost, candidateHost))
      return 3;
    return undefined;
  }

  // open(url) tab reuse: pick the best in-place navigation target among agent-owned tabs.
  // Threshold rank <= 2 (same hostname); rank 3 parent/child domains may be different sites.
  // Same rank prefers the active tab, else the last (newest) in the list.
  function selectTabForUrl(targetValue, tabs) {
    const target = parseUrl(targetValue);
    let best;
    for (const tab of tabs) {
      if (!tab.url) continue;
      let rank;
      try {
        rank = urlMatchRank(target, parseUrl(tab.url));
      } catch {
        continue; // a single bad URL must not break reuse matching
      }
      if (rank === undefined || rank > 2) continue;
      if (
        best === undefined ||
        rank < best.rank ||
        (rank === best.rank && (tab.active === true || best.tab.active !== true))
      ) {
        best = { tab, rank };
      }
    }
    return best?.tab;
  }

  function selectBrowserForUrl(infos, targetValue, tabsByBrowserId) {
    if (infos.length === 0) {
      throw new Error("No browser backend is available");
    }
    if (infos.length === 1) {
      return infos[0];
    }

    const target = parseUrl(targetValue);
    if (isLocalTarget(target)) {
      const iab = infos.find((info) => info.type === "iab");
      if (iab) return iab;
    }

    const matches = infos.flatMap((info) => {
      let best;
      for (const value of tabsByBrowserId.get(info.id) ?? []) {
        try {
          const rank = urlMatchRank(target, parseUrl(value));
          if (rank !== undefined && (best === undefined || rank < best)) best = rank;
        } catch {
          // a single bad backend URL must not break the whole registry
        }
      }
      return best === undefined ? [] : [{ info, matchRank: best }];
    });
    matches.sort(
      (left, right) =>
        left.matchRank - right.matchRank ||
        backendFallbackRank(left.info) - backendFallbackRank(right.info),
    );
    return matches[0]?.info ?? selectDefaultBrowser(infos) ?? infos[0];
  }

  // ---------- manifest.ts ----------
  const FALLBACK_MANIFEST = {
    version: 11,
    types: {
      BrowserViewportSize: "{ width: number; height: number }",
      DevicePresetName: "'iphone-se' | 'iphone-15' | 'pixel-8' | 'galaxy-s23' | 'ipad-mini' | 'ipad-pro-11' | 'laptop-1366' | 'desktop-1920' | 'desktop-2560'",
      DevicePreset: "{ name: string; kind: 'phone' | 'tablet' | 'desktop'; width: number; height: number; deviceScaleFactor: number; mobile: boolean; touch: boolean; userAgent: string }",
      NetworkEvent: "{ seq: number; id: string; url: string; method: string; status?: number; requestHeaders?: object; responseHeaders?: object; resourceType?: string; startMs: number; durationMs?: number; blocked?: boolean; bodyText?: string; bodyTruncated?: boolean; bodyOmittedReason?: string }",
      ConsoleLevel: "'log' | 'info' | 'warn' | 'error' | 'debug'",
      ConsoleEntry: "{ seq: number; level: ConsoleLevel; text: string; url?: string; line?: number; column?: number; ts: number }",
      PageErrorEntry: "{ seq: number; message: string; stack?: string; url?: string; line?: number; column?: number; ts: number }",
      BrowserCookie: "{ name: string; value: string; url?: string; domain?: string; path?: string; expires?: number; httpOnly?: boolean; secure?: boolean; sameSite?: 'Strict' | 'Lax' | 'None' }",
      BrowserSessionDump: "{ version: 1; url: string; cookies: BrowserCookie[]; localStorage: Record<string, string>; sessionStorage: Record<string, string> }",
      TabInfo:
        "{ id: string; active?: boolean; title?: string; url?: string; viewport: BrowserViewportSize }",
    },
    objects: {
      Agent: {
        members: [
          { name: "browsers", kind: "property", signature: "browsers: Browsers" },
          { name: "documentation", kind: "property", signature: "documentation: Documentation" },
        ],
      },
      Documentation: {
        members: [{ name: "get", kind: "method", signature: "get(name: string): Promise<string>" }],
      },
      Browsers: {
        members: [
          ...["list", "get", "getDefault", "getForUrl"].map((name) => ({
            name,
            kind: "method",
            signature: `${name}(...)`,
          })),
          {
            name: "open",
            kind: "method",
            signature: "open(url?: string, options?: { reuseTab?: boolean }): Promise<Tab>",
          },
        ],
      },
      Browser: {
        members: [
          { name: "browserId", kind: "property", signature: "browserId: string" },
          {
            name: "capabilities",
            kind: "property",
            signature: "capabilities: BrowserCapabilityCollection",
          },
          {
            name: "documentation",
            kind: "method",
            signature: "documentation(): Promise<string>",
          },
          { name: "tabs", kind: "property", signature: "tabs: Tabs" },
          { name: "user", kind: "property", signature: "user: BrowserUser" },
        ],
      },
      BrowserUser: {
        members: [
          {
            name: "claimTab",
            kind: "method",
            signature: "claimTab(tab): Promise<Tab>",
            unsupportedByDefaultIn: ["iab", "cdp"],
          },
          {
            name: "history",
            kind: "method",
            signature: "history(options): Promise<BrowserHistoryEntry[]>",
            unsupportedByDefaultIn: ["iab"],
          },
          {
            name: "openTabs",
            kind: "method",
            signature: "openTabs(): Promise<BrowserUserTabInfo[]>",
          },
        ],
      },
      Tabs: {
        members: [
          ...["get", "new", "selected"].map((name) => ({
            name,
            kind: "method",
            signature: `${name}(...)`,
          })),
          {
            name: "list",
            kind: "method",
            signature: "list(): Promise<TabInfo[]>",
          },
          {
            name: "finalize",
            kind: "method",
            signature: "finalize(options): Promise<void>",
            unsupportedByDefaultIn: ["iab", "cdp"],
          },
        ],
      },
      Tab: {
        members: [
          { name: "id", kind: "property", signature: "id: string" },
          {
            name: "capabilities",
            kind: "property",
            signature: "capabilities: TabCapabilityCollection",
          },
          ...[
            "back",
            "close",
            "forward",
            "getJsDialog",
            "goto",
            "reload",
            "screenshot",
            "title",
            "url",
          ].map((name) => ({ name, kind: "method", signature: `${name}(...)` })),
          {
            name: "finalize",
            kind: "method",
            signature: "finalize(options?): Promise<void>",
            unsupportedByDefaultIn: ["iab", "cdp"],
          },
          ...["markDeliverable", "markHandoff"].map((name) => ({
            name,
            kind: "method",
            signature: `${name}(): Promise<void>`,
            unsupportedByDefaultIn: ["iab", "cdp"],
          })),
          { name: "cua", kind: "property", signature: "cua: CUAAPI" },
          { name: "dom_cua", kind: "property", signature: "dom_cua: DomCUAAPI" },
          {
            name: "playwright",
            kind: "property",
            signature: "playwright: PlaywrightAPI",
          },
          {
            name: "recording",
            kind: "property",
            signature: "recording: BrowserRecordingAPI",
          },
          {
            name: "setViewportSize",
            kind: "method",
            signature:
              "setViewportSize(viewportSize: { width: number; height: number }): Promise<void>",
            command: "browserViewportSet",
          },
          {
            name: "viewportSize",
            kind: "method",
            signature: "viewportSize(): { width: number; height: number } | null",
          },
          { name: "network", kind: "property", signature: "network: BrowserNetworkAPI", requiresCapabilities: ["tab:network"] },
          { name: "blocking", kind: "property", signature: "blocking: BrowserBlockingAPI", requiresCapabilities: ["tab:blocking"] },
          { name: "console", kind: "property", signature: "console: BrowserConsoleAPI", requiresCapabilities: ["tab:console"] },
          { name: "cookies", kind: "property", signature: "cookies: BrowserCookiesAPI", requiresCapabilities: ["tab:cookies"] },
          { name: "storage", kind: "property", signature: "storage: BrowserStorageAPI", requiresCapabilities: ["tab:storage"] },
          { name: "emulation", kind: "property", signature: "emulation: BrowserEmulationAPI", requiresCapabilities: ["tab:emulation"] },
          { name: "exportSession", kind: "method", signature: "exportSession(): Promise<BrowserSessionDump>", requiresCapabilities: ["tab:cookies", "tab:storage"] },
          { name: "importSession", kind: "method", signature: "importSession(session: BrowserSessionDump): Promise<{ storageApplied?: boolean; note?: string }>", requiresCapabilities: ["tab:cookies", "tab:storage"] },
          { name: "setNetworkThrottle", kind: "method", signature: "setNetworkThrottle(preset: 'offline' | 'slow-3g' | 'fast-3g' | '4g' | 'none'): Promise<void>", requiresCapabilities: ["tab:throttle"] },
          { name: "networkThrottle", kind: "method", signature: "networkThrottle(): Promise<{ preset: string; offline: boolean; latencyMs: number; downKbps: number; upKbps: number }>", requiresCapabilities: ["tab:throttle"] },
          { name: "applyDevicePreset", kind: "method", signature: "applyDevicePreset(name: DevicePresetName): Promise<DevicePreset>", requiresCapabilities: ["tab:emulation"] },
          { name: "listDevicePresets", kind: "method", signature: "listDevicePresets(): DevicePreset[]", requiresCapabilities: ["tab:emulation"] },
        ],
      },
      BrowserNetworkAPI: {
        members: [
          { name: "enable", kind: "method", signature: "enable(options?: { bodyMaxBytes?: number; textTypesOnly?: boolean }): Promise<void>" },
          { name: "disable", kind: "method", signature: "disable(): Promise<void>" },
          { name: "events", kind: "method", signature: "events(query?: { sinceSeq?: number; limit?: number; urlGlob?: string; method?: string; resourceType?: string }): Promise<{ events: NetworkEvent[]; nextSeq: number; dropped: number; timing?: object[]; bodiesCaptured?: boolean }>" },
        ],
      },
      BrowserBlockingAPI: {
        members: [
          { name: "presets", kind: "method", signature: "presets(): string[]" },
          { name: "set", kind: "method", signature: "set(patterns: string[]): Promise<void>" },
          { name: "usePreset", kind: "method", signature: "usePreset(name: string): Promise<void>" },
          { name: "get", kind: "method", signature: "get(): Promise<{ patterns: string[]; blockedCount: number }>" },
          { name: "clear", kind: "method", signature: "clear(): Promise<void>" },
        ],
      },
      BrowserConsoleAPI: {
        members: [
          { name: "logs", kind: "method", signature: "logs(query?: { sinceSeq?: number; limit?: number; levels?: ConsoleLevel[] }): Promise<{ entries: ConsoleEntry[]; nextSeq: number; dropped: number }>" },
          { name: "errors", kind: "method", signature: "errors(query?: { sinceSeq?: number; limit?: number }): Promise<{ entries: PageErrorEntry[]; nextSeq: number; dropped: number }>" },
          { name: "clear", kind: "method", signature: "clear(): Promise<void>" },
        ],
      },
      BrowserCookiesAPI: {
        members: [
          { name: "get", kind: "method", signature: "get(filter?: { url?: string; domain?: string }): Promise<BrowserCookie[]>" },
          { name: "set", kind: "method", signature: "set(cookie: BrowserCookie): Promise<void>" },
          { name: "clear", kind: "method", signature: "clear(filter?: { url?: string; domain?: string }): Promise<void>" },
        ],
      },
      BrowserStorageAPI: {
        members: [
          { name: "get", kind: "method", signature: "get(area: 'local' | 'session', options?: { origin?: string }): Promise<Record<string, string>>" },
          { name: "set", kind: "method", signature: "set(area, key: string, value: string): Promise<void>" },
          { name: "remove", kind: "method", signature: "remove(area, key: string): Promise<void>" },
          { name: "clear", kind: "method", signature: "clear(area): Promise<void>" },
        ],
      },
      BrowserEmulationAPI: {
        members: [
          { name: "setUserAgent", kind: "method", signature: "setUserAgent(userAgent: string | null): Promise<void>" },
          { name: "setDeviceMetrics", kind: "method", signature: "setDeviceMetrics(metrics: { width: number; height: number; deviceScaleFactor?: number; mobile?: boolean; touch?: boolean } | null): Promise<void>" },
          { name: "setTouch", kind: "method", signature: "setTouch(enabled: boolean): Promise<void>" },
        ],
      },
      BrowserRecordingAPI: {
        members: [
          {
            name: "start",
            kind: "method",
            signature: "start(options?): Promise<BrowserRecordingJob>",
            command: "recordingStart",
            unsupportedByDefaultIn: ["extension", "cdp"],
          },
          {
            name: "status",
            kind: "method",
            signature: "status(recordingId, options?): Promise<BrowserRecordingJob>",
            command: "recordingStatus",
            unsupportedByDefaultIn: ["extension", "cdp"],
          },
          {
            name: "cancel",
            kind: "method",
            signature: "cancel(recordingId): Promise<BrowserRecordingJob>",
            command: "recordingCancel",
            unsupportedByDefaultIn: ["extension", "cdp"],
          },
        ],
      },
      BrowserCapabilityCollection: {
        members: ["get", "list"].map((name) => ({
          name,
          kind: "method",
          signature: `${name}(...)`,
        })),
      },
      TabCapabilityCollection: {
        members: ["get", "list"].map((name) => ({
          name,
          kind: "method",
          signature: `${name}(...)`,
        })),
      },
      PlaywrightAPI: {
        members: [
          {
            name: "domSnapshot",
            kind: "method",
            signature: "domSnapshot(): Promise<string>",
            command: "playwright",
          },
          {
            name: "elementInfo",
            kind: "method",
            signature: "elementInfo(options: ElementInfoOptions): Promise<ElementInfo[]>",
            command: "playwright",
            documented: false,
          },
          {
            name: "elementScreenshot",
            kind: "method",
            signature: "elementScreenshot(options: ElementScreenshotOptions): Promise<Uint8Array>",
            command: "playwright",
            documented: false,
          },
          {
            name: "evaluate",
            kind: "method",
            signature: "evaluate(pageFunction, arg?, options?): Promise<TResult>",
            command: "playwright",
          },
          {
            name: "expectNavigation",
            kind: "method",
            signature: "expectNavigation(action, options?): Promise<T>",
            command: "playwright",
          },
          {
            name: "frameLocator",
            kind: "method",
            signature: "frameLocator(selector: string): PlaywrightFrameLocator",
          },
          {
            name: "getByLabel",
            kind: "method",
            signature: "getByLabel(text, options?): PlaywrightLocator",
          },
          {
            name: "getByPlaceholder",
            kind: "method",
            signature: "getByPlaceholder(text, options?): PlaywrightLocator",
          },
          {
            name: "getByRole",
            kind: "method",
            signature: "getByRole(role, options?): PlaywrightLocator",
          },
          {
            name: "getByTestId",
            kind: "method",
            signature: "getByTestId(testId: string): PlaywrightLocator",
          },
          {
            name: "getByText",
            kind: "method",
            signature: "getByText(text, options?): PlaywrightLocator",
          },
          {
            name: "locator",
            kind: "method",
            signature: "locator(selector: string): PlaywrightLocator",
          },
          {
            name: "waitForEvent",
            kind: "method",
            signature: "waitForEvent(event, options?): Promise<PlaywrightDownload>",
            command: "playwright",
            declarations: [
              {
                signature: 'waitForEvent(event: "download", options?): Promise<PlaywrightDownload>',
              },
              {
                signature:
                  'waitForEvent(event: "filechooser", options?): Promise<PlaywrightFileChooser>',
                unsupportedByDefaultIn: ["iab"],
              },
            ],
          },
          {
            name: "waitForLoadState",
            kind: "method",
            signature: "waitForLoadState(options?): Promise<void>",
            command: "playwright",
          },
          {
            name: "waitForTimeout",
            kind: "method",
            signature: "waitForTimeout(timeoutMs: number): Promise<void>",
            command: "playwrightWaitForTimeout",
          },
          {
            name: "waitForURL",
            kind: "method",
            signature: "waitForURL(url: string, options?): Promise<void>",
            command: "playwright",
          },
        ],
      },
      PlaywrightFrameLocator: {
        members: [
          "frameLocator",
          "getByLabel",
          "getByPlaceholder",
          "getByRole",
          "getByTestId",
          "getByText",
          "locator",
        ].map((name) => ({
          name,
          kind: "method",
          signature: `${name}(...): PlaywrightLocator`,
        })),
      },
      PlaywrightLocator: {
        members: [
          "all",
          "allTextContents",
          "and",
          "check",
          "click",
          "count",
          "dblclick",
          "downloadMedia",
          "evaluate",
          "fill",
          "filter",
          "first",
          "getAttribute",
          "getByLabel",
          "getByPlaceholder",
          "getByRole",
          "getByTestId",
          "getByText",
          "innerText",
          "isEnabled",
          "isVisible",
          "last",
          "locator",
          "nth",
          "or",
          "press",
          "selectOption",
          "setChecked",
          "textContent",
          "type",
          "uncheck",
          "waitFor",
        ].map((name) => ({
          name,
          kind: "method",
          signature: `${name}(...)`,
          command: [
            "all",
            "and",
            "filter",
            "first",
            "getByLabel",
            "getByPlaceholder",
            "getByRole",
            "getByTestId",
            "getByText",
            "last",
            "locator",
            "nth",
            "or",
          ].includes(name)
            ? undefined
            : "playwright",
        })),
      },
      PlaywrightDownload: {
        members: [
          {
            name: "path",
            kind: "method",
            signature: "path(options?): Promise<string | null>",
            command: "playwright",
            documented: false,
          },
        ],
      },
      PlaywrightFileChooser: {
        members: [
          { name: "isMultiple", kind: "method", signature: "isMultiple(): boolean" },
          {
            name: "setFiles",
            kind: "method",
            signature: "setFiles(files, options?): Promise<void>",
            command: "playwright",
            unsupportedByDefaultIn: ["iab"],
          },
        ],
      },
      CUAAPI: {
        members: [
          ...["click", "double_click", "drag", "keypress", "move", "scroll", "type"].map((name) => ({
            name,
            kind: "method",
            signature: `${name}(...)`,
          })),
          {
            name: "downloadMedia",
            kind: "method",
            signature: "downloadMedia(options): Promise<void>",
            unsupportedByDefaultIn: ["iab"],
            documented: false,
          },
        ],
      },
      DomCUAAPI: {
        members: [
          ...["click", "double_click", "get_visible_dom", "keypress", "scroll", "type"].map(
            (name) => ({ name, kind: "method", signature: `${name}(...)` }),
          ),
          {
            name: "downloadMedia",
            kind: "method",
            signature: "downloadMedia(options): Promise<void>",
            unsupportedByDefaultIn: ["iab"],
            documented: false,
          },
        ],
      },
    },
  };

  function isManifest(value) {
    if (!value || typeof value !== "object") return false;
    const record = value;
    return (
      typeof record.version === "number" &&
      Boolean(record.objects && typeof record.objects === "object")
    );
  }

  function pathJoin(root, rel) {
    if (!root) return rel;
    return root.endsWith("/") ? root + rel : `${root}/${rel}`;
  }

  function loadBrowserApiManifest(documentationRoot) {
    if (!documentationRoot) return FALLBACK_MANIFEST;
    const path = pathJoin(documentationRoot, "api.json");
    if (!host.fileExists(path)) return FALLBACK_MANIFEST;
    try {
      const parsed = JSON.parse(host.readFile(path));
      return isManifest(parsed) ? parsed : FALLBACK_MANIFEST;
    } catch {
      return FALLBACK_MANIFEST;
    }
  }

  function capabilityIds(descriptor, scope) {
    return new Set(((descriptor.capabilities ?? {})[scope] ?? []).map((capability) => capability.id));
  }

  class BrowserApiPolicy {
    constructor(manifest, descriptor) {
      this.manifest = manifest;
      this._members = new Map();
      this._browserCapabilities = capabilityIds(descriptor, "browser");
      this._tabCapabilities = capabilityIds(descriptor, "tab");
      this._descriptor = descriptor;
      for (const [objectName, object] of Object.entries(manifest.objects)) {
        for (const member of object.members ?? []) {
          this._members.set(`${objectName}.${member.name}`, member);
        }
      }
    }

    isKnown(objectName, memberName) {
      return this._members.has(`${objectName}.${memberName}`);
    }

    supports(objectName, memberName) {
      const key = `${objectName}.${memberName}`;
      const member = this._members.get(key);
      if (!member) return true;
      let supported = this._supportsRequirement(member);
      if (supported && member.declarations?.length) {
        supported = member.declarations.some((declaration) =>
          this._supportsRequirement(declaration),
        );
      }
      return this._descriptor.apiSupportOverrides?.[key] ?? supported;
    }

    supportedMembers(objectName) {
      return (this.manifest.objects[objectName]?.members ?? [])
        .filter((member) => this.supports(objectName, member.name))
        .map((member) => ({
          ...member,
          ...(member.declarations
            ? {
                declarations: member.declarations.filter((declaration) =>
                  this._supportsRequirement(declaration),
                ),
              }
            : {}),
        }));
    }

    updateDescriptor(descriptor) {
      this._descriptor = descriptor;
      this._browserCapabilities.clear();
      this._tabCapabilities.clear();
      for (const id of capabilityIds(descriptor, "browser")) this._browserCapabilities.add(id);
      for (const id of capabilityIds(descriptor, "tab")) this._tabCapabilities.add(id);
    }

    _supportsRequirement(requirement) {
      if ((requirement.unsupportedByDefaultIn ?? []).includes(this._descriptor.type)) return false;
      return !requirement.requiresCapabilities?.some((capability) => {
        const separator = capability.indexOf(":");
        if (separator > 0) {
          const scope = capability.slice(0, separator);
          const id = capability.slice(separator + 1);
          if (scope === "browser") return !this._browserCapabilities.has(id);
          if (scope === "tab") return !this._tabCapabilities.has(id);
        }
        return !this._browserCapabilities.has(capability) && !this._tabCapabilities.has(capability);
      });
    }
  }

  // Unsupported members are invisible to reads and `in` checks instead of throwing
  // NotImplemented on call.
  function createBrowserApiProxy(target, objectName, policy, options = {}) {
    const isHidden = (property) => {
      if (typeof property !== "string") return false;
      const known = policy.isKnown(objectName, property);
      return known ? !policy.supports(objectName, property) : options.hideUnknown === true;
    };
    const handler = {
      get(current, property, receiver) {
        if (isHidden(property)) return undefined;
        const value = Reflect.get(current, property, receiver);
        return options.hideUnknown && typeof value === "function" ? value.bind(current) : value;
      },
      has(current, property) {
        if (isHidden(property)) return false;
        return Reflect.has(current, property);
      },
      getOwnPropertyDescriptor(current, property) {
        if (isHidden(property)) return undefined;
        return Reflect.getOwnPropertyDescriptor(current, property);
      },
      ownKeys(current) {
        return Reflect.ownKeys(current).filter((property) => !isHidden(property));
      },
    };
    return new Proxy(target, handler);
  }

  // ---------- documentation.ts ----------
  function documentApplies(document, descriptor, api) {
    const when = document.when;
    if (!when) return true;
    if (!descriptor) return false;
    if (when.browserTypes && !when.browserTypes.includes(descriptor.type)) return false;
    const browserCapabilities = new Set(
      (descriptor.capabilities.browser ?? []).map((capability) => capability.id),
    );
    const tabCapabilities = new Set(
      (descriptor.capabilities.tab ?? []).map((capability) => capability.id),
    );
    if (when.requiredBrowserCapabilities?.some((id) => !browserCapabilities.has(id))) return false;
    if (when.requiredTabCapabilities?.some((id) => !tabCapabilities.has(id))) return false;
    if (when.requiredApiMembers?.length) {
      const policy = new BrowserApiPolicy(api, descriptor);
      if (
        when.requiredApiMembers.some((member) => {
          const separator = member.indexOf(".");
          return (
            separator <= 0 ||
            !policy.supports(member.slice(0, separator), member.slice(separator + 1))
          );
        })
      ) {
        return false;
      }
    }
    return true;
  }

  const FALLBACK_DOCUMENTATION = [
    "# Built-in Browser Automation API",
    "",
    // Browser Use MCP 已是每次调用 fresh kernel；fallback 不能继续诱导模型复用 global binding。
    "The official browser-use plugin docs are unavailable, and every Browser Use call starts in a fresh kernel. Start with `await agent.browsers.list()`, then select a reported runtime browser with `const browser = await agent.browsers.getDefault()` or the matching `get()` / `getForUrl(url)` selection. Repeat the same verified selection in each call without switching backend.",
    "Backend types are `iab | extension | cdp`; Playwright is a tab API surface, not a backend. Never assume an unlisted backend is available.",
    "High-level methods return payloads directly and throw `BrowserCommandError` on failure.",
    "Before each logical tab-operation batch, return the complete `browser.tabs.list()` result in a dedicated observation cell. Each `TabInfo` includes `viewport: BrowserViewportSize`. After the model inspects the list, match by stable id or verified URL/title and call `tabs.get(id)` in the next cell; if no controlled tab matches, inspect and claim `browser.user.openTabs()` before creating a new tab.",
    // 模型每次对同站 URL 都走 tabs.new()，任务结束后 IAB 堆满标签页。
    // open() 现在内置同站复用（激活 + 原地跳转），文档必须把 open() 教成默认导航入口。
    "`agent.browsers.open(url)` is the default navigation entry: it reuses an existing same-site controlled tab (same hostname), activates it so the user sees it, and navigates in place instead of stacking new tabs. Only pass `{ reuseTab: false }` (or use `browser.tabs.new()`) when the task genuinely needs a parallel independent tab.",
    "For a genuinely new URL with no intended existing page, use `const tab = await browser.tabs.new()`, run `await tab.goto(url)`, then run `await tab.playwright.waitForLoadState({ state: \"domcontentloaded\" })` before returning the first title, URL, or DOM observation.",
    "After every successful `tab.goto(url)`, explicitly call `await tab.playwright.waitForLoadState({ state: \"domcontentloaded\" })` before the first title, URL, or DOM observation. Keep this confirmation in the model-visible trajectory even when goto() has already settled the backend navigation. Do not replace it with networkidle or a fixed sleep; routine URL/load-state waits remain capped at 3000ms.",
    "If the latest domSnapshot already contains the target, use its facts directly. Do not use evaluate() to rediscover related elements, enumerate inputs, dump HTML, walk the DOM, or probe guessed selectors.",
    "Never guess locator labels, accessible names, placeholders, selectors, or URL patterns. If count() is 0, do not action-wait: take a fresh domSnapshot() and rebuild. After timeout/strict/parse failure, never retry the same locator.",
    // 快照里的 heading/text 可能由祖先卡片处理点击，不能因缺少 link role 就放弃或猜测新角色。
    "A snapshot-proven heading or visible text does not need a `link` or `button` role to be clicked. Do not replace a snapshot-proven `heading` with a guessed `link` role. When user intent authorizes navigation and the actual target is unique, click it directly.",
    // 两套 tab 查询分开返回时，模型会在第一套结果后重新决策并跳过 popup 来源。
    "Use at most one state-changing action per observation cycle. An unchanged source-tab URL does not prove the click failed. Judge an action by whether its expected effect appeared, not by whether `browser.tabs.list()` is non-empty. An existing source tab or unrelated controlled tab is not an action effect. When an action may open a popup/new tab and the source tab does not show the expected effect, read `browser.tabs.list()` and `browser.user.openTabs()` unconditionally in the same observation cell. Prefer `const [controlledTabs, userTabs] = await Promise.all([browser.tabs.list(), browser.user.openTabs()]);`. Return `{ controlledTabs, userTabs }` as that cell's final result so the model makes one decision from both lists. Do not return the controlled list first or decide whether to query user tabs from its contents.",
    "playwright.evaluate() and locator.evaluate() execute JavaScript in the page context and may change page state. Use them for page-side logic that cannot be expressed through the high-level locator API; use normal action methods when they communicate the intended interaction more clearly.",
    "Routine locator, URL/load-state wait, and evaluate operations default to and are capped at 3000ms; fixed tab.playwright.waitForTimeout(ms) is separate.",
    // delta 28 bridge extensions. Members are capability-gated per backend: a missing member reads undefined.
    "Bridge extensions (a tab only has the members its backend advertises; check `typeof tab.network !== \"undefined\"` before use, never assume): `tab.network.enable({ bodyMaxBytes?, textTypesOnly? })`, `tab.network.events({ sinceSeq?, limit?, urlGlob?, method?, resourceType? })` returns `{ events, nextSeq, dropped }` (ring buffer of 500; text bodies capped by bodyMaxBytes, default 262144, max 1048576) for scraping XHR/fetch behind pages. `tab.blocking.set(patterns)`, `tab.blocking.usePreset('ads-trackers')`, `tab.blocking.get()` returns `{ patterns, blockedCount }`; the blocked count is also on `getState()`. `tab.console.logs({ sinceSeq?, limit?, levels? })` and `tab.console.errors(...)` return `{ entries, nextSeq, dropped }` (ring buffer of 1000), `tab.console.clear()`.",
    "Cookies and storage: `tab.cookies.get/set/clear({ url? | domain? })`, `tab.storage.get/set/remove/clear('local' | 'session', ...)`, `tab.exportSession()` returns `{ version: 1, url, cookies, localStorage, sessionStorage }` and `tab.importSession(dump)` restores it (backup/transfer; storage is applied only when the tab is already on the dump URL origin, so reload afterwards and check the returned `storageApplied`). Session dumps contain credentials: never print them or write them anywhere the user did not ask for.",
    "Emulation: `tab.emulation.setUserAgent(ua | null)`, `tab.emulation.setDeviceMetrics({ width, height, deviceScaleFactor?, mobile?, touch? } | null)`, `tab.emulation.setTouch(bool)`. Throttling: `tab.setNetworkThrottle('offline' | 'slow-3g' | 'fast-3g' | '4g' | 'none')` (slow-3g 2000ms/400kbps, fast-3g 562ms/1600kbps down 750 up, 4g 170ms/9000kbps; backends without native throttling honour only what they can) and `tab.networkThrottle()`.",
    "Device presets set viewport, device metrics, touch and user agent together: `await tab.applyDevicePreset(name)`, `tab.listDevicePresets()`. Names: iphone-se (375x667 @2x), iphone-15 (393x852 @3x), pixel-8 (412x915 @2.625x), galaxy-s23 (360x780 @3x), ipad-mini (744x1133 @2x), ipad-pro-11 (834x1194 @2x), laptop-1366 (1366x768), desktop-1920 (1920x1080), desktop-2560 (2560x1440). `agent.browsers.open(url, { device, userAgent, deviceMetrics, touch, networkThrottle, blockList, watchNetwork })` applies these defaults before the first navigation; an option the backend cannot honour throws `BrowserCommandError` with code `capability_unsupported`.",
  ].join("\n");

  function readJson(path) {
    if (!host.fileExists(path)) return undefined;
    try {
      return JSON.parse(host.readFile(path));
    } catch {
      return undefined;
    }
  }

  function readMarkdown(root, relativePath) {
    const path = pathJoin(root, relativePath);
    if (!host.fileExists(path)) return undefined;
    try {
      return host.readFile(path).trim();
    } catch {
      return undefined;
    }
  }

  function formatApi(api) {
    if (!api) return "";
    const lines = [];
    lines.push("## API manifest");
    if (api.entrypoints && api.entrypoints.length > 0) {
      lines.push("- entrypoints:");
      for (const entrypoint of api.entrypoints) lines.push(`  - \`${entrypoint}\``);
    }
    if (api.semantics) {
      lines.push("- semantics:");
      for (const [key, value] of Object.entries(api.semantics)) lines.push(`  - ${key}: ${value}`);
    }
    if (api.types) {
      lines.push("- types:");
      for (const [name, declaration] of Object.entries(api.types)) {
        lines.push(`  - \`${name}\`: \`${declaration}\``);
      }
    }
    if (api.objects) {
      lines.push("- objects:");
      for (const [name, object] of Object.entries(api.objects)) {
        lines.push(`  - ${name}`);
        for (const member of object.members ?? []) {
          if (member.documented === false) continue;
          const signatures = member.declarations?.length
            ? member.declarations
                .filter((declaration) => declaration.documented !== false)
                .map((declaration) => declaration.signature)
            : [member.signature];
          for (const signature of signatures) lines.push(`    - ${member.kind} \`${signature}\``);
        }
      }
    }
    return lines.join("\n");
  }

  function effectiveApi(api, descriptor) {
    if (!descriptor) {
      return {
        ...api,
        objects: Object.fromEntries(
          Object.entries(api.objects).map(([objectName, object]) => [
            objectName,
            {
              members: object.members
                .filter(
                  (member) =>
                    (member.unsupportedByDefaultIn?.length ?? 0) === 0 &&
                    (member.requiresCapabilities?.length ?? 0) === 0,
                )
                .map((member) => ({
                  ...member,
                  ...(member.declarations
                    ? {
                        declarations: member.declarations.filter(
                          (declaration) =>
                            (declaration.unsupportedByDefaultIn?.length ?? 0) === 0 &&
                            (declaration.requiresCapabilities?.length ?? 0) === 0,
                        ),
                      }
                    : {}),
                })),
            },
          ]),
        ),
      };
    }
    const policy = new BrowserApiPolicy(api, descriptor);
    return {
      ...api,
      objects: Object.fromEntries(
        Object.keys(api.objects).map((objectName) => [
          objectName,
          { members: policy.supportedMembers(objectName) },
        ]),
      ),
    };
  }

  function loadBrowserDocumentation(documentationRoot, name, descriptor) {
    if (!documentationRoot) {
      if (name) throw new Error(`Browser documentation not found: ${name}`);
      return FALLBACK_DOCUMENTATION;
    }
    const apiPath = pathJoin(documentationRoot, "api.json");
    const hasApi = host.fileExists(apiPath);
    const api = loadBrowserApiManifest(documentationRoot);
    const manifest = readJson(pathJoin(documentationRoot, "documents.json"));
    if (!hasApi && !manifest) {
      if (name) throw new Error(`Browser documentation not found: ${name}`);
      return FALLBACK_DOCUMENTATION;
    }

    if (name) {
      const document = manifest?.documents?.find((candidate) => {
        const pathName = candidate.path?.replace(/\.md$/u, "");
        return (
          (candidate.name === name || pathName === name) &&
          documentApplies(candidate, descriptor, api)
        );
      });
      const markdown = document?.path ? readMarkdown(documentationRoot, document.path) : undefined;
      if (!markdown) throw new Error(`Browser documentation not found: ${name}`);
      return markdown;
    }

    const sections = [];
    if (descriptor) {
      sections.push(
        [
          "# Selected Browser",
          `- Name: ${descriptor.name}`,
          `- Type: ${descriptor.type}`,
          `- ID: ${descriptor.id}`,
          "Recreate this browser wrapper in every fresh Browser Use call using the same verified selection. A new user turn, fresh kernel, or tab error does not invalidate the browser backend; select another browser only when the browser-selection policy requires it.",
          "If a tab is stale or missing later, recover or create a tab after inspecting current tab facts; never switch browser backend merely to recover a tab. Empty controlled-tab lists are normal after explicit close or session release and do not invalidate the selected browser backend.",
        ].join("\n"),
      );
    }
    const title = manifest?.title ?? "Built-in Browser Automation API";
    sections.push(`# ${title}`);
    const apiText = formatApi(effectiveApi(api, descriptor));
    if (apiText) sections.push(apiText);
    for (const doc of manifest?.documents ?? []) {
      if (!doc.path || doc.mode === "lookup" || !documentApplies(doc, descriptor, api)) continue;
      const markdown = readMarkdown(documentationRoot, doc.path);
      if (markdown) sections.push(markdown);
    }
    return sections.filter(Boolean).join("\n\n").trim() || FALLBACK_DOCUMENTATION;
  }

  // ---------- playwright.ts ----------
  const locatorDetails = Symbol("zcode.playwright.locatorDetails");
  const setObjectWrapper = Symbol("zcode.playwright.setObjectWrapper");
  const publicMembers = {
    PlaywrightAPI: new Set([
      "domSnapshot",
      "elementInfo",
      "elementScreenshot",
      "evaluate",
      "expectNavigation",
      "frameLocator",
      "getByLabel",
      "getByPlaceholder",
      "getByRole",
      "getByTestId",
      "getByText",
      "locator",
      "waitForEvent",
      "waitForLoadState",
      "waitForTimeout",
      "waitForURL",
    ]),
    PlaywrightFrameLocator: new Set([
      "frameLocator",
      "getByLabel",
      "getByPlaceholder",
      "getByRole",
      "getByTestId",
      "getByText",
      "locator",
    ]),
    PlaywrightLocator: new Set([
      "all",
      "allTextContents",
      "and",
      "check",
      "click",
      "count",
      "dblclick",
      "downloadMedia",
      "evaluate",
      "fill",
      "filter",
      "first",
      "getAttribute",
      "getByLabel",
      "getByPlaceholder",
      "getByRole",
      "getByTestId",
      "getByText",
      "innerText",
      "isEnabled",
      "isVisible",
      "last",
      "locator",
      "nth",
      "or",
      "press",
      "selectOption",
      "setChecked",
      "textContent",
      "type",
      "uncheck",
      "waitFor",
    ]),
    PlaywrightDownload: new Set(["path"]),
    PlaywrightFileChooser: new Set(["isMultiple", "setFiles"]),
  };

  const defaultObjectWrapper = (value, objectName) =>
    new Proxy(value, {
      get(target, property) {
        if (typeof property === "string" && !publicMembers[objectName]?.has(property)) {
          return undefined;
        }
        const member = Reflect.get(target, property, target);
        return typeof member === "function" ? member.bind(target) : member;
      },
      has(target, property) {
        if (typeof property === "string" && !publicMembers[objectName]?.has(property)) return false;
        return Reflect.has(target, property);
      },
      ownKeys(target) {
        return Reflect.ownKeys(target).filter(
          (property) => typeof property !== "string" || publicMembers[objectName]?.has(property),
        );
      },
    });

  async function runAction(run, action) {
    const command = { method: "playwright", action };
    return expectOk(command, await run(command));
  }

  async function runValue(run, action) {
    return (await runAction(run, action)).value;
  }

  function withContext(error, context) {
    const message = error instanceof Error ? error.message : String(error);
    const wrapped = new Error(`${message}\n${context}`, { cause: error });
    if (error instanceof Error && error.stack) {
      const frames = error.stack.split("\n").slice(1).join("\n");
      if (frames) wrapped.stack = `${wrapped.name}: ${wrapped.message}\n${frames}`;
    }
    return wrapped;
  }

  function serializeMatcher(value, exact, method) {
    if (typeof value === "string") {
      const suffix = exact ? "s" : "i";
      return `${JSON.stringify(value)}${suffix}`;
    }
    if (value instanceof RegExp) return value.toString();
    throw new Error(`${method} requires a string or RegExp`);
  }

  function roleSelector(role, options) {
    if (!role) throw new Error("getByRole requires a role");
    const name =
      options.name === undefined
        ? ""
        : `[name=${serializeMatcher(options.name, Boolean(options.exact), "getByRole")}]`;
    return `internal:role=${role}${name}`;
  }

  function textSelector(text, exact) {
    return `internal:text=${serializeMatcher(text, exact, "getByText")}`;
  }

  function labelSelector(text, exact) {
    return `internal:label=${serializeMatcher(text, exact, "getByLabel")}`;
  }

  function placeholderSelector(text, exact) {
    return `internal:attr=[placeholder=${serializeMatcher(text, exact, "getByPlaceholder")}]`;
  }

  function testIdSelector(testId) {
    if (!testId) throw new Error("getByTestId requires a testId");
    return `internal:testid=[data-testid=${JSON.stringify(testId)}s]`;
  }

  function evaluateSource(method, pageFunction) {
    if (typeof pageFunction === "string") {
      if (!pageFunction) throw new Error(`${method} requires a pageFunction`);
      return { expression: pageFunction, expressionKind: "string" };
    }
    if (typeof pageFunction === "function") {
      return { expression: pageFunction.toString(), expressionKind: "function" };
    }
    throw new Error(`${method} requires a string or function`);
  }

  function validateCoordinates(method, options) {
    if (!Number.isFinite(options.x) || !Number.isFinite(options.y)) {
      throw new Error(`${method} requires numeric x and y coordinates`);
    }
  }

  function normalizeSelections(input) {
    const values = Array.isArray(input) ? input : [input];
    if (values.length === 0) throw new Error("locator.selectOption requires at least one value");
    return values.map((selection) => {
      if (typeof selection === "string") return { value: selection };
      if (!selection || typeof selection !== "object") {
        throw new Error("locator.selectOption requires a string or { value?, label?, index? }");
      }
      if (selection.value !== undefined && typeof selection.value !== "string") {
        throw new Error("locator.selectOption value must be a string");
      }
      if (selection.label !== undefined && typeof selection.label !== "string") {
        throw new Error("locator.selectOption label must be a string");
      }
      if (
        selection.index !== undefined &&
        (!Number.isInteger(selection.index) || selection.index < 0)
      ) {
        throw new Error("locator.selectOption index must be a non-negative integer");
      }
      if (
        selection.value === undefined &&
        selection.label === undefined &&
        selection.index === undefined
      ) {
        throw new Error("locator.selectOption requires value, label, or index for each selection");
      }
      return { ...selection };
    });
  }

  class PlaywrightLocator {
    constructor(run, owner, selector, wrap = defaultObjectWrapper) {
      this._run = run;
      this._owner = owner;
      this._selector = selector;
      this._wrap = wrap;
    }

    _create(selector) {
      return this._wrap(
        new PlaywrightLocator(this._run, this._owner, selector, this._wrap),
        "PlaywrightLocator",
      );
    }

    [locatorDetails]() {
      return { owner: this._owner, selector: this._selector };
    }

    _action(operation, fields = {}) {
      return runAction(this._run, {
        name: "locator",
        selector: this._selector,
        operation,
        ...fields,
      });
    }

    async _value(operation, fields = {}) {
      return (await this._action(operation, fields)).value;
    }

    async click(options = {}) {
      try {
        await this._action("click", options);
      } catch (error) {
        throw withContext(error, `waiting on click for selector ${this._selector}`);
      }
    }

    async dblclick(options = {}) {
      try {
        await this._action("dblclick", options);
      } catch (error) {
        throw withContext(error, `waiting on dblclick for selector ${this._selector}`);
      }
    }

    async selectOption(input, { timeoutMs } = {}) {
      try {
        await this._action("selectOption", { selections: normalizeSelections(input), timeoutMs });
      } catch (error) {
        throw withContext(error, `locator.selectOption failed for selector ${this._selector}`);
      }
    }

    async fill(value, { timeoutMs } = {}) {
      if (value == null) throw new Error("locator.fill requires a value");
      try {
        await this._action("fill", { value, replace: true, timeoutMs });
      } catch (error) {
        throw withContext(error, `locator.fill failed for selector ${this._selector}`);
      }
    }

    async type(value, { timeoutMs } = {}) {
      if (value == null) throw new Error("locator.type requires a value");
      try {
        await this._action("fill", { value, replace: false, timeoutMs });
      } catch (error) {
        throw withContext(error, `locator.type failed for selector ${this._selector}`);
      }
    }

    async press(value, { timeoutMs } = {}) {
      if (value == null) throw new Error("locator.press requires a value");
      try {
        await this._action("press", { value, timeoutMs });
      } catch (error) {
        throw withContext(error, `locator.press failed for selector ${this._selector}`);
      }
    }

    async setChecked(checked, options = {}) {
      if (typeof checked !== "boolean") throw new Error("locator.setChecked requires a boolean");
      try {
        await this._action("setChecked", { checked, ...options });
      } catch (error) {
        throw withContext(
          error,
          `locator.setChecked(${checked}) failed for selector ${this._selector}`,
        );
      }
    }

    check(options = {}) {
      return this.setChecked(true, options);
    }

    uncheck(options = {}) {
      return this.setChecked(false, options);
    }

    async waitFor(options) {
      if (!options?.state) throw new Error("locator.waitFor requires a state");
      try {
        await this._action("waitFor", options);
      } catch (error) {
        throw withContext(
          error,
          `locator.waitFor(${options.state}) timed out for selector ${this._selector}`,
        );
      }
    }

    count() {
      return this._value("count");
    }

    async all() {
      const count = await this.count();
      return Array.from({ length: count }, (_unused, index) => this.nth(index));
    }

    textContent({ timeoutMs } = {}) {
      return this._value("textContent", { timeoutMs });
    }

    innerText({ timeoutMs } = {}) {
      return this._value("innerText", { timeoutMs });
    }

    getAttribute(name, { timeoutMs } = {}) {
      if (!name) throw new Error("locator.getAttribute requires a name");
      return this._value("getAttribute", { attribute: name, timeoutMs });
    }

    isVisible() {
      return this._value("isVisible");
    }

    isEnabled() {
      return this._value("isEnabled");
    }

    allTextContents({ timeoutMs } = {}) {
      return this._value("allTextContents", { timeoutMs });
    }

    evaluate(pageFunction, arg, options) {
      return this._value("evaluate", {
        ...evaluateSource("locator.evaluate", pageFunction),
        arg,
        timeoutMs: options?.timeoutMs,
      });
    }

    async downloadMedia({ timeoutMs } = {}) {
      try {
        await this._action("downloadMedia", { timeoutMs });
      } catch (error) {
        throw withContext(error, `locator.downloadMedia failed for selector ${this._selector}`);
      }
    }

    locator(selector, options = {}) {
      if (!selector) throw new Error("locator.locator requires a selector");
      return this._create(`${this._selector} >> ${selector}`).filter(options);
    }

    first() {
      return this._create(`${this._selector} >> nth=0`);
    }

    last() {
      return this._create(`${this._selector} >> nth=-1`);
    }

    nth(index) {
      if (typeof index !== "number") throw new Error("locator.nth requires a numeric index");
      return this._create(`${this._selector} >> nth=${index}`);
    }

    and(locator) {
      const selector = this._compatibleSelector(locator, "locator.and");
      return this._create(`${this._selector} >> internal:and=${JSON.stringify(selector)}`);
    }

    or(locator) {
      const selector = this._compatibleSelector(locator, "locator.or");
      return this._create(`${this._selector} >> internal:or=${JSON.stringify(selector)}`);
    }

    filter(options = {}) {
      const selectors = [this._selector];
      if (options.hasText !== undefined) {
        selectors.push(
          `internal:has-text=${serializeMatcher(options.hasText, false, "locator.filter")}`,
        );
      }
      if (options.hasNotText !== undefined) {
        selectors.push(
          `internal:has-not-text=${serializeMatcher(options.hasNotText, false, "locator.filter")}`,
        );
      }
      if (options.has !== undefined) {
        const selector = this._compatibleSelector(options.has, "locator.filter has");
        selectors.push(`internal:has=${JSON.stringify(selector)}`);
      }
      if (options.hasNot !== undefined) {
        const selector = this._compatibleSelector(options.hasNot, "locator.filter hasNot");
        selectors.push(`internal:has-not=${JSON.stringify(selector)}`);
      }
      if (options.visible !== undefined) {
        if (typeof options.visible !== "boolean") {
          throw new Error("locator.filter visible must be a boolean");
        }
        selectors.push(`visible=${options.visible}`);
      }
      return this._create(selectors.join(" >> "));
    }

    getByRole(role, options = {}) {
      return this._child(roleSelector(role, options));
    }

    getByText(text, options = {}) {
      return this._child(textSelector(text, Boolean(options.exact)));
    }

    getByLabel(text, options = {}) {
      return this._child(labelSelector(text, Boolean(options.exact)));
    }

    getByPlaceholder(text, options = {}) {
      return this._child(placeholderSelector(text, Boolean(options.exact)));
    }

    getByTestId(testId) {
      return this._child(testIdSelector(testId));
    }

    _child(selector) {
      return this._create(`${this._selector} >> ${selector}`);
    }

    _compatibleSelector(locator, method) {
      if (!(locator instanceof PlaywrightLocator)) {
        throw new Error(`${method} requires a PlaywrightLocator`);
      }
      const details = locator[locatorDetails]();
      if (details.owner !== this._owner) throw new Error("Locators must belong to the same tab");
      return details.selector;
    }
  }

  class PlaywrightFrameLocator {
    constructor(run, owner, frameSelector, wrap = defaultObjectWrapper) {
      this._run = run;
      this._owner = owner;
      this._frameSelector = frameSelector;
      this._wrap = wrap;
    }

    locator(selector) {
      if (!selector) throw new Error("frameLocator.locator requires a selector");
      return this._wrap(
        new PlaywrightLocator(
          this._run,
          this._owner,
          `${this._frameSelector} >> internal:control=enter-frame >> ${selector}`,
          this._wrap,
        ),
        "PlaywrightLocator",
      );
    }

    frameLocator(selector) {
      if (!selector) throw new Error("frameLocator.frameLocator requires a selector");
      return this._wrap(
        new PlaywrightFrameLocator(
          this._run,
          this._owner,
          `${this._frameSelector} >> internal:control=enter-frame >> ${selector}`,
          this._wrap,
        ),
        "PlaywrightFrameLocator",
      );
    }

    getByRole(role, options = {}) {
      return this.locator(roleSelector(role, options));
    }
    getByText(text, options = {}) {
      return this.locator(textSelector(text, Boolean(options.exact)));
    }
    getByLabel(text, options = {}) {
      return this.locator(labelSelector(text, Boolean(options.exact)));
    }
    getByPlaceholder(text, options = {}) {
      return this.locator(placeholderSelector(text, Boolean(options.exact)));
    }
    getByTestId(testId) {
      return this.locator(testIdSelector(testId));
    }
  }

  class PlaywrightDownload {
    constructor(run, downloadId) {
      this._run = run;
      this._downloadId = downloadId;
    }

    path({ timeoutMs } = {}) {
      return runValue(this._run, {
        name: "downloadPath",
        downloadId: this._downloadId,
        timeoutMs,
      });
    }
  }

  class PlaywrightFileChooser {
    constructor(run, fileChooserId, multiple) {
      this._run = run;
      this._fileChooserId = fileChooserId;
      this._multiple = multiple;
    }

    isMultiple() {
      return this._multiple;
    }

    async setFiles(files, { timeoutMs } = {}) {
      if (files == null) throw new Error("fileChooser.setFiles requires files");
      const normalized = Array.isArray(files) ? files : [files];
      if (normalized.length === 0) {
        throw new Error("fileChooser.setFiles requires at least one file");
      }
      try {
        await runAction(this._run, {
          name: "fileChooserSetFiles",
          fileChooserId: this._fileChooserId,
          files: normalized,
          timeoutMs,
        });
      } catch (error) {
        throw withContext(error, "fileChooser.setFiles failed");
      }
    }
  }

  class PlaywrightAPI {
    constructor(run) {
      this._run = run;
      this._owner = {};
      this._wrap = defaultObjectWrapper;
    }

    [setObjectWrapper](wrap) {
      this._wrap = wrap;
    }

    evaluate(pageFunction, arg, options) {
      return runValue(this._run, {
        name: "evaluate",
        ...evaluateSource("playwright.evaluate", pageFunction),
        arg,
        timeoutMs: options?.timeoutMs,
      });
    }

    locator(selector) {
      if (!selector) throw new Error("playwright.locator requires a selector");
      return this._wrap(
        new PlaywrightLocator(this._run, this._owner, selector, this._wrap),
        "PlaywrightLocator",
      );
    }
    getByRole(role, options = {}) {
      return this.locator(roleSelector(role, options));
    }
    getByText(text, options = {}) {
      return this.locator(textSelector(text, Boolean(options.exact)));
    }
    getByLabel(text, options = {}) {
      return this.locator(labelSelector(text, Boolean(options.exact)));
    }
    getByPlaceholder(text, options = {}) {
      return this.locator(placeholderSelector(text, Boolean(options.exact)));
    }
    getByTestId(testId) {
      return this.locator(testIdSelector(testId));
    }
    frameLocator(selector) {
      if (!selector) throw new Error("playwright.frameLocator requires a selector");
      return this._wrap(
        new PlaywrightFrameLocator(this._run, this._owner, selector, this._wrap),
        "PlaywrightFrameLocator",
      );
    }

    async waitForURL(url, options = {}) {
      if (!url) throw new Error("playwright.waitForURL requires a url");
      await runAction(this._run, { name: "waitForURL", url, ...options });
    }

    async waitForLoadState(options = {}) {
      await runAction(this._run, { name: "waitForLoadState", ...options });
    }

    async waitForTimeout(timeoutMs) {
      if (!Number.isInteger(timeoutMs) || timeoutMs < 0) {
        throw new Error("playwright.waitForTimeout requires a non-negative integer");
      }
      const command = { method: "playwrightWaitForTimeout", timeoutMs };
      expectOk(command, await this._run(command));
    }

    async waitForEvent(event, options = {}) {
      if (event !== "download" && event !== "filechooser") {
        throw new Error("playwright.waitForEvent only supports 'download' and 'filechooser'");
      }
      const value = await runValue(this._run, {
        name: "waitForEvent",
        event,
        timeoutMs: options.timeoutMs,
      });
      return event === "download"
        ? this._wrap(new PlaywrightDownload(this._run, value.id), "PlaywrightDownload")
        : this._wrap(
            new PlaywrightFileChooser(this._run, value.id, Boolean(value.isMultiple)),
            "PlaywrightFileChooser",
          );
    }

    async expectNavigation(action, options = {}) {
      const wait = options.url
        ? this.waitForURL(options.url, {
            ...(options.timeoutMs === undefined ? {} : { timeoutMs: options.timeoutMs }),
            ...(options.waitUntil === undefined ? {} : { waitUntil: options.waitUntil }),
          })
        : this.waitForLoadState({
            ...(options.timeoutMs === undefined ? {} : { timeoutMs: options.timeoutMs }),
            ...(options.waitUntil === undefined ? {} : { state: options.waitUntil }),
          });
      const result = action();
      const [actionResult] = await Promise.all([result, wait]);
      return actionResult;
    }

    elementInfo(options) {
      validateCoordinates("playwright.elementInfo", options);
      return runValue(this._run, { name: "elementInfo", ...options });
    }

    async elementScreenshot(options) {
      validateCoordinates("playwright.elementScreenshot", options);
      const result = await runAction(this._run, { name: "elementScreenshot", ...options });
      if (!result.image) throw new Error("Browser result missing image");
      return base64ToBytes(result.image.base64);
    }

    domSnapshot() {
      return runValue(this._run, { name: "domSnapshot" });
    }
  }

  function createPlaywrightAPI(run) {
    return defaultObjectWrapper(new PlaywrightAPI(run), "PlaywrightAPI");
  }

  function configurePlaywrightObjectWrapper(api, wrap) {
    api[setObjectWrapper](wrap);
    return wrap(api, "PlaywrightAPI");
  }

  const BROWSER_VIEWPORT_LIMITS = { minWidth: 320, maxWidth: 3840, minHeight: 320, maxHeight: 2160 };
  // ---------- facade.ts ----------
  /* eslint-disable max-lines -- Browser/Tab/Tabs facade 共享 selection、transport 与对象 identity；拆分前保持同一连接状态机。 */
  class BrowserCapability {
      id;
      description;
      #readDocumentation;
      constructor(id, description, readDocumentation) {
          this.id = id;
          this.description = description;
          this.#readDocumentation = readDocumentation;
      }
      async documentation() {
          return this.#readDocumentation(this.id);
      }
  }
  class VisibilityBrowserCapability extends BrowserCapability {
      execute;
      constructor(info, readDocumentation, execute) {
          super(info.id, info.description, readDocumentation);
          this.execute = execute;
      }
      async get() {
          const command = { method: "browserVisibilityGet" };
          const result = expectOk(command, await this.execute(command));
          if (typeof result.value !== "boolean") {
              throw new Error("Browser visibility result is missing a boolean value");
          }
          return result.value;
      }
      async set(visible) {
          if (typeof visible !== "boolean")
              throw new TypeError("visibility.set requires a boolean");
          const command = { method: "browserVisibilitySet", visible };
          expectOk(command, await this.execute(command));
      }
  }
  class BrowserCapabilityCollection {
      execute;
      assertAvailable;
      #read;
      #readDocumentation;
      constructor(read, readDocumentation, execute, assertAvailable = () => undefined) {
          this.execute = execute;
          this.assertAvailable = assertAvailable;
          this.#read = read;
          this.#readDocumentation = readDocumentation;
      }
      async list() {
          this.assertAvailable();
          return this.#read().map((capability) => ({ ...capability }));
      }
      async get(id) {
          this.assertAvailable();
          const capability = this.#read().find((candidate) => candidate.id === id);
          if (!capability)
              throw new Error(`Browser capability '${id}' is unavailable`);
          if (id === "visibility" && this.execute) {
              return new VisibilityBrowserCapability(capability, this.#readDocumentation, this.execute);
          }
          return new BrowserCapability(capability.id, capability.description, this.#readDocumentation);
      }
  }
  class BrowserRecordingAPI {
      run;
      constructor(run) {
          this.run = run;
      }
      async start(options = {}) {
          const command = { method: "recordingStart", options };
          const result = await this.run(command);
          return expectPayload(command, result, result.recording, "recording");
      }
      async status(recordingId, options = {}) {
          if (!recordingId)
              throw new TypeError("recording.status requires a recording id");
          const command = {
              method: "recordingStatus",
              recordingId,
              ...options,
          };
          const result = await this.run(command);
          return expectPayload(command, result, result.recording, "recording");
      }
      async cancel(recordingId) {
          if (!recordingId)
              throw new TypeError("recording.cancel requires a recording id");
          const command = { method: "recordingCancel", recordingId };
          const result = await this.run(command);
          return expectPayload(command, result, result.recording, "recording");
      }
  }
  function validateViewportSize(viewportSize) {
      if (!Number.isInteger(viewportSize?.width) ||
          viewportSize.width < BROWSER_VIEWPORT_LIMITS.minWidth ||
          viewportSize.width > BROWSER_VIEWPORT_LIMITS.maxWidth ||
          !Number.isInteger(viewportSize?.height) ||
          viewportSize.height < BROWSER_VIEWPORT_LIMITS.minHeight ||
          viewportSize.height > BROWSER_VIEWPORT_LIMITS.maxHeight) {
          throw new TypeError(`setViewportSize requires integer width ${BROWSER_VIEWPORT_LIMITS.minWidth}..${BROWSER_VIEWPORT_LIMITS.maxWidth} ` +
              `and height ${BROWSER_VIEWPORT_LIMITS.minHeight}..${BROWSER_VIEWPORT_LIMITS.maxHeight}`);
      }
  }
  function cuaButton(button = 1) {
      if (button === 2)
          return "middle";
      if (button === 3)
          return "right";
      if (button === 1)
          return "left";
      throw new Error(`Unsupported CUA mouse button: ${button}`);
  }
  function cuaModifiers(keys = []) {
      return keys.filter((key) => ["Alt", "Control", "ControlOrMeta", "Meta", "Shift"].includes(key));
  }
  // ---------- delta 28: bridge extensions (network / blocking / console / cookies / storage /
  // emulation / throttle / device presets). Every member is gated by a tab capability id the
  // backend descriptor must advertise (see the FALLBACK manifest); a backend that does not
  // advertise it never sees the member (reads undefined). ----------
  const NETWORK_LIMITS = { bodyMaxBytes: 1048576, defaultBodyMaxBytes: 262144, maxEvents: 500, maxLogs: 1000 };
  const THROTTLE_PRESETS = {
    offline: { offline: true, latencyMs: 0, downKbps: 0, upKbps: 0 },
    "slow-3g": { offline: false, latencyMs: 2000, downKbps: 400, upKbps: 400 },
    "fast-3g": { offline: false, latencyMs: 562, downKbps: 1600, upKbps: 750 },
    "4g": { offline: false, latencyMs: 170, downKbps: 9000, upKbps: 9000 },
    // downKbps/upKbps 0 means "unlimited" unless offline is true.
    none: { offline: false, latencyMs: 0, downKbps: 0, upKbps: 0 },
  };
  const UA_IPHONE = "Mozilla/5.0 (iPhone; CPU iPhone OS 17_5 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/17.5 Mobile/15E148 Safari/604.1";
  const UA_IPAD = "Mozilla/5.0 (iPad; CPU OS 17_5 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/17.5 Mobile/15E148 Safari/604.1";
  const UA_ANDROID_PHONE = (model) =>
    `Mozilla/5.0 (Linux; Android 14; ${model}) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/126.0.0.0 Mobile Safari/537.36`;
  const UA_DESKTOP = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/126.0.0.0 Safari/537.36";
  const DEVICE_PRESETS = {
    "iphone-se": { kind: "phone", width: 375, height: 667, deviceScaleFactor: 2, mobile: true, touch: true, userAgent: UA_IPHONE },
    "iphone-15": { kind: "phone", width: 393, height: 852, deviceScaleFactor: 3, mobile: true, touch: true, userAgent: UA_IPHONE },
    "pixel-8": { kind: "phone", width: 412, height: 915, deviceScaleFactor: 2.625, mobile: true, touch: true, userAgent: UA_ANDROID_PHONE("Pixel 8") },
    "galaxy-s23": { kind: "phone", width: 360, height: 780, deviceScaleFactor: 3, mobile: true, touch: true, userAgent: UA_ANDROID_PHONE("SM-S911B") },
    "ipad-mini": { kind: "tablet", width: 744, height: 1133, deviceScaleFactor: 2, mobile: true, touch: true, userAgent: UA_IPAD },
    "ipad-pro-11": { kind: "tablet", width: 834, height: 1194, deviceScaleFactor: 2, mobile: true, touch: true, userAgent: UA_IPAD },
    "laptop-1366": { kind: "desktop", width: 1366, height: 768, deviceScaleFactor: 1, mobile: false, touch: false, userAgent: UA_DESKTOP },
    "desktop-1920": { kind: "desktop", width: 1920, height: 1080, deviceScaleFactor: 1, mobile: false, touch: false, userAgent: UA_DESKTOP },
    "desktop-2560": { kind: "desktop", width: 2560, height: 1440, deviceScaleFactor: 1, mobile: false, touch: false, userAgent: UA_DESKTOP },
  };
  const BLOCK_PRESETS = {
    "ads-trackers": [
      "*.doubleclick.net", "*.googlesyndication.com", "*.googleadservices.com", "*.google-analytics.com",
      "*.googletagmanager.com", "*.googletagservices.com", "*.adservice.google.com", "*.facebook.net",
      "*.connect.facebook.net", "*.scorecardresearch.com", "*.quantserve.com", "*.taboola.com",
      "*.outbrain.com", "*.adnxs.com", "*.criteo.com", "*.hotjar.com", "*.segment.io", "*.mixpanel.com",
      "*.amplitude.com", "*.ads-twitter.com",
    ],
  };
  const COOKIE_SAME_SITE = ["Strict", "Lax", "None"];
  const CONSOLE_LEVELS = ["log", "info", "warn", "error", "debug"];

  function optionalSeq(name, value, min, max) {
    if (value === undefined) return;
    if (!Number.isInteger(value) || value < min || value > max)
      throw new TypeError(`${name} requires an integer ${min}..${max}`);
  }
  function requireText(name, value) {
    if (typeof value !== "string" || value.trim() === "") throw new TypeError(`${name} requires a non-empty string`);
  }
  function requireArea(area) {
    if (area !== "local" && area !== "session") throw new TypeError("storage area must be 'local' or 'session'");
  }
  function validatePatterns(patterns) {
    if (!Array.isArray(patterns) || patterns.length > 500)
      throw new TypeError("blocking.set requires an array of at most 500 glob or domain patterns");
    for (const pattern of patterns) {
      if (typeof pattern !== "string" || pattern.trim() === "" || pattern.length > 200)
        throw new TypeError("blocking patterns must be non-empty strings of at most 200 characters");
    }
  }
  function resolveThrottle(preset) {
    const resolved = Object.prototype.hasOwnProperty.call(THROTTLE_PRESETS, preset) ? THROTTLE_PRESETS[preset] : undefined;
    if (!resolved)
      throw new TypeError(`setNetworkThrottle requires preset one of ${Object.keys(THROTTLE_PRESETS).join(", ")}`);
    return resolved;
  }
  function resolveDevicePreset(name) {
    const preset = typeof name === "string" && Object.prototype.hasOwnProperty.call(DEVICE_PRESETS, name) ? DEVICE_PRESETS[name] : undefined;
    if (!preset)
      throw new TypeError(`applyDevicePreset requires a preset one of ${Object.keys(DEVICE_PRESETS).join(", ")}`);
    return preset;
  }
  function validateDeviceMetrics(metrics) {
    validateViewportSize(metrics);
    const dpr = metrics.deviceScaleFactor;
    if (dpr !== undefined && !(typeof dpr === "number" && dpr >= 0.5 && dpr <= 5))
      throw new TypeError("setDeviceMetrics requires deviceScaleFactor 0.5..5");
    for (const key of ["mobile", "touch"]) {
      if (metrics[key] !== undefined && typeof metrics[key] !== "boolean")
        throw new TypeError(`setDeviceMetrics requires ${key} to be a boolean`);
    }
  }
  function pickDefined(source, keys) {
    const out = {};
    for (const key of keys) if (source?.[key] !== undefined) out[key] = source[key];
    return out;
  }

  class BrowserNetworkAPI {
    constructor(run) {
      this.run = run;
    }
    async enable(options = {}) {
      optionalSeq("network.enable bodyMaxBytes", options.bodyMaxBytes, 1, NETWORK_LIMITS.bodyMaxBytes);
      if (options.textTypesOnly !== undefined && typeof options.textTypesOnly !== "boolean")
        throw new TypeError("network.enable requires textTypesOnly to be a boolean");
      const command = { method: "networkEnable", ...pickDefined(options, ["bodyMaxBytes", "textTypesOnly"]) };
      expectOk(command, await this.run(command));
    }
    async disable() {
      const command = { method: "networkDisable" };
      expectOk(command, await this.run(command));
    }
    /** Query the per-tab ring buffer (500 events). Pass the returned nextSeq as sinceSeq to page forward. */
    async events(query = {}) {
      optionalSeq("network.events sinceSeq", query.sinceSeq, 0, Number.MAX_SAFE_INTEGER);
      optionalSeq("network.events limit", query.limit, 1, NETWORK_LIMITS.maxEvents);
      for (const key of ["urlGlob", "method", "resourceType"]) {
        if (query[key] !== undefined) requireText(`network.events ${key}`, query[key]);
      }
      const command = {
        method: "getNetworkEvents",
        ...pickDefined(query, ["sinceSeq", "limit", "urlGlob", "resourceType"]),
        ...(query.method !== undefined ? { httpMethod: query.method } : {}),
      };
      const result = expectOk(command, await this.run(command));
      return {
        events: result.events ?? [], nextSeq: result.nextSeq ?? 0, dropped: result.dropped ?? 0,
        // backends that cannot read bodies (iab) say so; success timings may arrive as a separate array
        ...(result.timing !== undefined ? { timing: result.timing } : {}),
        ...(result.bodiesCaptured !== undefined ? { bodiesCaptured: result.bodiesCaptured } : {}),
      };
    }
  }

  class BrowserBlockingAPI {
    constructor(run) {
      this.run = run;
    }
    presets() {
      return Object.keys(BLOCK_PRESETS);
    }
    /** Replace the block list. Patterns are globs (`*` / `**`) over the full URL, or domains (`ads.example.com`, `*.tracker.net`). */
    async set(patterns) {
      validatePatterns(patterns);
      const command = { method: "setBlockList", patterns: [...patterns] };
      expectOk(command, await this.run(command));
    }
    async usePreset(name) {
      if (!Object.prototype.hasOwnProperty.call(BLOCK_PRESETS, name))
        throw new TypeError(`blocking.usePreset requires a preset one of ${Object.keys(BLOCK_PRESETS).join(", ")}`);
      await this.set(BLOCK_PRESETS[name]);
    }
    async get() {
      const command = { method: "getBlockList" };
      const result = expectOk(command, await this.run(command));
      return { patterns: result.patterns ?? [], blockedCount: result.blockedCount ?? 0 };
    }
    async clear() {
      const command = { method: "clearBlockList" };
      expectOk(command, await this.run(command));
    }
  }

  class BrowserConsoleAPI {
    constructor(run) {
      this.run = run;
    }
    /** console.* entries `{ seq, level, text, url, line, column, ts }` from the per-tab ring buffer (1000). */
    async logs(query = {}) {
      optionalSeq("console.logs sinceSeq", query.sinceSeq, 0, Number.MAX_SAFE_INTEGER);
      optionalSeq("console.logs limit", query.limit, 1, NETWORK_LIMITS.maxLogs);
      if (query.levels !== undefined) {
        if (!Array.isArray(query.levels) || query.levels.length === 0 || query.levels.some((l) => !CONSOLE_LEVELS.includes(l)))
          throw new TypeError(`console.logs requires levels from ${CONSOLE_LEVELS.join(", ")}`);
      }
      const command = { method: "getConsoleLogs", ...pickDefined(query, ["sinceSeq", "limit", "levels"]) };
      const result = expectOk(command, await this.run(command));
      return { entries: result.entries ?? [], nextSeq: result.nextSeq ?? 0, dropped: result.dropped ?? 0 };
    }
    /** Unhandled page errors `{ seq, message, stack, url, line, column, ts }`. */
    async errors(query = {}) {
      optionalSeq("console.errors sinceSeq", query.sinceSeq, 0, Number.MAX_SAFE_INTEGER);
      optionalSeq("console.errors limit", query.limit, 1, NETWORK_LIMITS.maxLogs);
      const command = { method: "getPageErrors", ...pickDefined(query, ["sinceSeq", "limit"]) };
      const result = expectOk(command, await this.run(command));
      return { entries: result.entries ?? [], nextSeq: result.nextSeq ?? 0, dropped: result.dropped ?? 0 };
    }
    async clear() {
      const command = { method: "clearConsoleLogs" };
      expectOk(command, await this.run(command));
    }
  }

  class BrowserCookiesAPI {
    constructor(run) {
      this.run = run;
    }
    async get(filter = {}) {
      for (const key of ["url", "domain"]) if (filter[key] !== undefined) requireText(`cookies.get ${key}`, filter[key]);
      const command = { method: "getCookies", ...pickDefined(filter, ["url", "domain"]) };
      return expectOk(command, await this.run(command)).cookies ?? [];
    }
    async set(cookie) {
      requireText("cookies.set name", cookie?.name);
      if (typeof cookie.value !== "string") throw new TypeError("cookies.set requires a string value");
      if (cookie.url === undefined && cookie.domain === undefined)
        throw new TypeError("cookies.set requires url or domain");
      if (cookie.sameSite !== undefined && !COOKIE_SAME_SITE.includes(cookie.sameSite))
        throw new TypeError(`cookies.set requires sameSite one of ${COOKIE_SAME_SITE.join(", ")}`);
      const command = {
        method: "setCookie",
        ...pickDefined(cookie, ["name", "value", "url", "domain", "path", "expires", "httpOnly", "secure", "sameSite"]),
      };
      expectOk(command, await this.run(command));
    }
    /** Clears cookies for a url or domain; with no filter clears every cookie the backend holds for this tab. */
    async clear(filter = {}) {
      for (const key of ["url", "domain"]) if (filter[key] !== undefined) requireText(`cookies.clear ${key}`, filter[key]);
      const command = { method: "clearCookies", ...pickDefined(filter, ["url", "domain"]) };
      expectOk(command, await this.run(command));
    }
  }

  class BrowserStorageAPI {
    constructor(run) {
      this.run = run;
    }
    async get(area, options = {}) {
      requireArea(area);
      if (options.origin !== undefined) requireText("storage.get origin", options.origin);
      const command = { method: "getStorage", area, ...pickDefined(options, ["origin"]) };
      return expectOk(command, await this.run(command)).storage ?? {};
    }
    async set(area, key, value) {
      requireArea(area);
      requireText("storage.set key", key);
      if (typeof value !== "string") throw new TypeError("storage.set requires a string value");
      const command = { method: "setStorageItem", area, key, value };
      expectOk(command, await this.run(command));
    }
    async remove(area, key) {
      requireArea(area);
      requireText("storage.remove key", key);
      const command = { method: "removeStorageItem", area, key };
      expectOk(command, await this.run(command));
    }
    async clear(area) {
      requireArea(area);
      const command = { method: "clearStorage", area };
      expectOk(command, await this.run(command));
    }
  }

  class BrowserEmulationAPI {
    constructor(run) {
      this.run = run;
    }
    /** Pass null to restore the backend default user agent. */
    async setUserAgent(userAgent) {
      if (userAgent !== null) requireText("emulation.setUserAgent userAgent", userAgent);
      const command = userAgent === null ? { method: "setUserAgent", reset: true } : { method: "setUserAgent", userAgent };
      expectOk(command, await this.run(command));
    }
    /** `{ width, height, deviceScaleFactor?, mobile?, touch? }`; null restores defaults. */
    async setDeviceMetrics(metrics) {
      if (metrics !== null) validateDeviceMetrics(metrics);
      const command = metrics === null
        ? { method: "setDeviceMetrics", reset: true }
        : { method: "setDeviceMetrics", ...pickDefined(metrics, ["width", "height", "deviceScaleFactor", "mobile", "touch"]) };
      expectOk(command, await this.run(command));
    }
    async setTouch(enabled) {
      if (typeof enabled !== "boolean") throw new TypeError("emulation.setTouch requires a boolean");
      const command = { method: "setTouchEmulation", enabled };
      expectOk(command, await this.run(command));
    }
  }

  class RawTab {
      run;
      constructor(run) {
          this.run = run;
      }
      navigate(url) {
          return this.run({ method: "navigate", url });
      }
      getState() {
          return this.run({ method: "getState" });
      }
      screenshot(opts) {
          return this.run({ method: "screenshot", ...opts });
      }
      back() {
          return this.run({ method: "back" });
      }
      forward() {
          return this.run({ method: "forward" });
      }
      reload() {
          return this.run({ method: "reload" });
      }
      snapshot(opts) {
          return this.run({ method: "snapshot", ...opts });
      }
      click(target, opts) {
          if (typeof target === "string") {
              return this.run({ method: "click", ref: target, ...opts });
          }
          const { x, y, ...rest } = target;
          return this.run({ method: "click", x, y, ...rest, ...opts });
      }
      type(text, opts) {
          return this.run({ method: "type", text, ref: opts?.ref });
      }
      press(key, opts) {
          return this.run({ method: "press", key, ref: opts?.ref, modifiers: opts?.modifiers });
      }
      scroll(opts) {
          return this.run({ method: "scroll", ...opts });
      }
      hover(target) {
          if (typeof target === "string") {
              return this.run({ method: "hover", ref: target });
          }
          return this.run({ method: "hover", x: target.x, y: target.y });
      }
      select(ref, values) {
          return this.run({ method: "select", ref, values });
      }
      check(ref, checked = true) {
          return this.run({ method: "check", ref, checked });
      }
      drag(from, to, opts) {
          const fromPart = typeof from === "string" ? { fromRef: from } : { from };
          const toPart = typeof to === "string" ? { toRef: to } : { to };
          return this.run({ method: "drag", ...fromPart, ...toPart, ...opts });
      }
      close() {
          return this.run({ method: "close" });
      }
      elementInfo(x, y) {
          return this.run({ method: "elementInfo", x, y });
      }
      evaluate(expressionOrFn) {
          const expression = typeof expressionOrFn === "function" ? `(${expressionOrFn.toString()})()` : expressionOrFn;
          return this.run({ method: "evaluate", expression });
      }
      getDialog() {
          return this.run({ method: "getDialog" });
      }
      handleDialog(accept, promptText) {
          return this.run({ method: "handleDialog", accept, promptText });
      }
  }
  class DialogBase {
      type;
      respond;
      constructor(type, respond) {
          this.type = type;
          this.respond = respond;
      }
      dismiss() {
          return this.respond(false);
      }
  }
  class AlertDialog extends DialogBase {
  }
  class BeforeUnloadDialog extends DialogBase {
  }
  class ConfirmDialog extends DialogBase {
      accept() {
          return this.respond(true);
      }
  }
  class PromptDialog extends DialogBase {
      accept(text) {
          return this.respond(true, text);
      }
  }
  function createJsDialog(dialog, respond) {
      switch (dialog.type) {
          case "confirm":
              return new ConfirmDialog("confirm", respond);
          case "prompt":
              return new PromptDialog("prompt", respond);
          case "beforeunload":
              return new BeforeUnloadDialog("beforeunload", respond);
          default:
              return new AlertDialog("alert", respond);
      }
  }
  class Tab {
      execute;
      tabId;
      id;
      raw;
      capabilities;
      playwright;
      recording;
      network;
      blocking;
      console;
      cookies;
      storage;
      emulation;
      wrapObject = (value, _objectName) => value;
      viewportSizeValue;
      // D32.5(2): آخر حالة من رد navigate — يغني استدعاء getState التالي مباشرة بعد
      // التنقل (النمط الأكثر تكرارًا في سجل الاستدعاءات: goto ثم getState فورًا).
      lastStateValue = null;
      constructor(execute, tabId, summary, capabilityDescriptors = [], readCapabilityDocumentation = () => "") {
          this.execute = execute;
          this.tabId = tabId;
          this.id = tabId ?? "";
          this.raw = new RawTab((command) => this.run(command));
          this.capabilities = new BrowserCapabilityCollection(() => capabilityDescriptors, readCapabilityDocumentation);
          this.playwright = createPlaywrightAPI((command) => this.run(command));
          this.recording = new BrowserRecordingAPI((command) => this.run(command));
          this.network = new BrowserNetworkAPI((command) => this.run(command));
          this.blocking = new BrowserBlockingAPI((command) => this.run(command));
          this.console = new BrowserConsoleAPI((command) => this.run(command));
          this.cookies = new BrowserCookiesAPI((command) => this.run(command));
          this.storage = new BrowserStorageAPI((command) => this.run(command));
          this.emulation = new BrowserEmulationAPI((command) => this.run(command));
          this.viewportSizeValue = summary?.viewport ? { ...summary.viewport } : null;
      }
      run(command) {
          const withTab = this.tabId ? { ...command, tabId: this.tabId } : command;
          return this.execute(withTab);
      }
      /** Browser connection capability policy 在对象建好后注入，并保持 Playwright 对象 identity。 */
      applyPlaywrightPolicy(policy) {
          const wrap = (value, objectName) => createBrowserApiProxy(value, objectName, policy, { hideUnknown: true });
          this.wrapObject = wrap;
          this.playwright = configurePlaywrightObjectWrapper(this.playwright, wrap);
          this.recording = wrap(this.recording, "BrowserRecordingAPI");
          this.network = wrap(this.network, "BrowserNetworkAPI");
          this.blocking = wrap(this.blocking, "BrowserBlockingAPI");
          this.console = wrap(this.console, "BrowserConsoleAPI");
          this.cookies = wrap(this.cookies, "BrowserCookiesAPI");
          this.storage = wrap(this.storage, "BrowserStorageAPI");
          this.emulation = wrap(this.emulation, "BrowserEmulationAPI");
          return this;
      }
      async action(command) {
          expectOk(command, await this.run(command));
      }
      async goto(url) {
          // D32.5(2): رد navigate من backend الهاتف يحمل state+image جاهزين — نلتقطهما
          // هنا بدل النداء اللاحق الشائع getState/screenshot (نمط goto→getState الفوري).
          const result = await this.run({ method: "navigate", url });
          expectOk({ method: "navigate", url }, result);
          if (result.state) {
              this.lastStateValue = result.state;
          }
      }
      async url() {
          return (await this.getState()).url || undefined;
      }
      async title() {
          return (await this.getState()).title || undefined;
      }
      async navigate(url) {
          await this.goto(url);
      }
      async getState() {
          // D32.5(2): استهلاك لمرة واحدة — أول getState بعد goto يقرأ الحالة التي
          // وصلت مع رد navigate (خليّة أقل)، ثم يطلب حقيقة جديدة من الحاكم.
          const captured = this.lastStateValue;
          if (captured) {
              this.lastStateValue = null;
              return captured;
          }
          const command = { method: "getState" };
          const result = await this.run(command);
          return expectPayload(command, result, result.state, "state");
      }
      /** 对齐 Playwright Page.setViewportSize；ZCode 额外施加内置自由尺寸的安全边界。 */
      async setViewportSize(viewportSize) {
          validateViewportSize(viewportSize);
          await this.action({ method: "browserViewportSet", ...viewportSize });
          this.viewportSizeValue = { ...viewportSize };
      }
      /** 对齐 Playwright Page.viewportSize；返回本次 tab binding 最近一次观察到的实际值。 */
      viewportSize() {
          return this.viewportSizeValue ? { ...this.viewportSizeValue } : null;
      }
      /** Whole-tab session dump `{ version: 1, url, cookies, localStorage, sessionStorage }` for backup/transfer. */
      async exportSession() {
          const command = { method: "exportSession" };
          const result = await this.run(command);
          return expectPayload(command, result, result.session, "session");
      }
      /** Restores a dump produced by exportSession() for the session URL origin; storage applies only when the tab is already on that origin, so reload after import (reply carries storageApplied/note). */
      async importSession(session) {
          if (!session || typeof session !== "object" || session.version !== 1)
              throw new TypeError("importSession requires a session object from exportSession() with version 1");
          for (const key of ["cookies"]) {
              if (!Array.isArray(session[key])) throw new TypeError(`importSession requires session.${key} to be an array`);
          }
          for (const key of ["localStorage", "sessionStorage"]) {
              if (session[key] !== undefined && (typeof session[key] !== "object" || session[key] === null || Array.isArray(session[key])))
                  throw new TypeError(`importSession requires session.${key} to be an object of string values`);
          }
          const command = { method: "importSession", session };
          const result = expectOk(command, await this.run(command));
          return pickDefined(result, ["storageApplied", "note"]);
      }
      /** Presets: offline, slow-3g, fast-3g, 4g, none. Resolved to latency/throughput here; the backend applies what it can. */
      async setNetworkThrottle(preset) {
          const resolved = resolveThrottle(preset);
          await this.action({ method: "setNetworkThrottle", preset, ...resolved });
      }
      async networkThrottle() {
          const command = { method: "getNetworkThrottle" };
          const result = expectOk(command, await this.run(command));
          return result.throttle ?? { preset: "none", ...THROTTLE_PRESETS.none };
      }
      /** Named device preset: viewport + device metrics + touch + user agent together. */
      async applyDevicePreset(name) {
          const preset = resolveDevicePreset(name);
          await this.setViewportSize({ width: preset.width, height: preset.height });
          await this.emulation.setDeviceMetrics({
              width: preset.width, height: preset.height, deviceScaleFactor: preset.deviceScaleFactor,
              mobile: preset.mobile, touch: preset.touch,
          });
          await this.emulation.setUserAgent(preset.userAgent);
          return { name, ...preset };
      }
      listDevicePresets() {
          return Object.entries(DEVICE_PRESETS).map(([name, preset]) => ({ name, ...preset }));
      }
      async screenshot(opts) {
          const command = { method: "screenshot", ...opts };
          const result = await this.run(command);
          const image = expectPayload(command, result, result.image, "image");
          return base64ToBytes(image.base64);
      }
      async back() {
          await this.action({ method: "back" });
      }
      async forward() {
          await this.action({ method: "forward" });
      }
      async reload() {
          await this.action({ method: "reload" });
      }
      async snapshot(opts) {
          const command = { method: "snapshot", ...opts };
          const result = await this.run(command);
          return expectPayload(command, result, result.snapshot, "snapshot");
      }
      async click(target, opts) {
          await this.action(typeof target === "string"
              ? { method: "click", ref: target, ...opts }
              : (() => {
                  const { x, y, ...rest } = target;
                  return { method: "click", x, y, ...rest, ...opts };
              })());
      }
      async type(text, opts) {
          await this.action({ method: "type", text, ref: opts?.ref });
      }
      async press(key, opts) {
          await this.action({ method: "press", key, ref: opts?.ref, modifiers: opts?.modifiers });
      }
      async scroll(opts) {
          await this.action({ method: "scroll", ...opts });
      }
      async hover(target) {
          await this.action(typeof target === "string"
              ? { method: "hover", ref: target }
              : { method: "hover", x: target.x, y: target.y });
      }
      async select(ref, values) {
          await this.action({ method: "select", ref, values });
      }
      async check(ref, checked = true) {
          await this.action({ method: "check", ref, checked });
      }
      async drag(from, to, opts) {
          const fromPart = typeof from === "string" ? { fromRef: from } : { from };
          const toPart = typeof to === "string" ? { toRef: to } : { to };
          await this.action({ method: "drag", ...fromPart, ...toPart, ...opts });
      }
      async close() {
          await this.action({ method: "close" });
      }
      async finalize(opts) {
          await this.action({ method: "finalize", deliverable: opts?.deliverable });
      }
      async markDeliverable() {
          await this.action({ method: "markDeliverable", tabId: this.id });
      }
      async markHandoff() {
          await this.action({ method: "markHandoff", tabId: this.id });
      }
      async elementInfo(x, y) {
          const command = { method: "elementInfo", x, y };
          const result = expectOk(command, await this.run(command));
          return result.element;
      }
      async evaluate(expressionOrFn) {
          const expression = typeof expressionOrFn === "function" ? `(${expressionOrFn.toString()})()` : expressionOrFn;
          const command = { method: "evaluate", expression };
          const result = expectOk(command, await this.run(command));
          return result.value;
      }
      async getDialog() {
          const command = { method: "getDialog" };
          const result = expectOk(command, await this.run(command));
          return result.dialog ?? null;
      }
      async getJsDialog() {
          const dialog = await this.getDialog();
          if (!dialog)
              return undefined;
          const value = createJsDialog(dialog, (accept, promptText) => this.handleDialog(accept, promptText));
          const objectName = dialog.type === "confirm"
              ? "ConfirmDialog"
              : dialog.type === "prompt"
                  ? "PromptDialog"
                  : dialog.type === "beforeunload"
                      ? "BeforeUnloadDialog"
                      : "AlertDialog";
          return this.wrapObject(value, objectName);
      }
      async handleDialog(accept, promptText) {
          await this.action({ method: "handleDialog", accept, promptText });
      }
      get cua() {
          return this.wrapObject({
              click: ({ x, y, button, keypress }) => {
                  const modifiers = cuaModifiers(keypress);
                  return this.action({
                      method: "click",
                      x,
                      y,
                      button: cuaButton(button),
                      ...(modifiers.length > 0 ? { modifiers } : {}),
                  });
              },
              double_click: ({ x, y, keypress }) => {
                  const modifiers = cuaModifiers(keypress);
                  return this.action({
                      method: "click",
                      x,
                      y,
                      doubleClick: true,
                      ...(modifiers.length > 0 ? { modifiers } : {}),
                  });
              },
              downloadMedia: ({ x, y }) => this.action({ method: "click", x, y }),
              drag: ({ keys, path }) => {
                  if (path.length === 0)
                      throw new Error("cua.drag requires a non-empty path");
                  const modifiers = cuaModifiers(keys);
                  return this.action({
                      method: "cuaDrag",
                      path,
                      ...(modifiers.length > 0 ? { modifiers } : {}),
                  });
              },
              keypress: ({ keys }) => this.action({ method: "cuaKeypress", keys }),
              move: ({ x, y, keys }) => {
                  const modifiers = cuaModifiers(keys);
                  return this.action({
                      method: "hover",
                      x,
                      y,
                      ...(modifiers.length > 0 ? { modifiers } : {}),
                  });
              },
              scroll: ({ x, y, keypress, scrollX, scrollY }) => {
                  const modifiers = cuaModifiers(keypress);
                  return this.action({
                      method: "cuaScroll",
                      x,
                      y,
                      scrollX,
                      scrollY,
                      ...(modifiers.length > 0 ? { modifiers } : {}),
                  });
              },
              type: ({ text }) => this.action({ method: "type", text }),
          }, "CUAAPI");
      }
      get dom_cua() {
          return this.wrapObject({
              get_visible_dom: () => this.snapshot(),
              click: ({ node_id }) => this.action({ method: "click", ref: node_id }),
              double_click: ({ node_id }) => this.action({ method: "click", ref: node_id, doubleClick: true }),
              downloadMedia: ({ node_id }) => this.action({ method: "click", ref: node_id }),
              type: ({ text }) => this.action({ method: "type", text }),
              scroll: ({ node_id, x, y }) => this.action({ method: "domCuaScroll", nodeId: node_id, scrollX: x, scrollY: y }),
              keypress: ({ keys }) => this.action({ method: "cuaKeypress", keys }),
          }, "DomCUAAPI");
      }
  }
  class BrowserTabs {
      execute;
      wrapTab;
      capabilities;
      readCapabilityDocumentation;
      constructor(execute, wrapTab = (tab) => tab, capabilities = [], readCapabilityDocumentation = () => "") {
          this.execute = execute;
          this.wrapTab = wrapTab;
          this.capabilities = capabilities;
          this.readCapabilityDocumentation = readCapabilityDocumentation;
      }
      tab(summary) {
          return this.wrapTab(new Tab(this.execute, summary.tabId, summary, this.capabilities, this.readCapabilityDocumentation));
      }
      async summaries() {
          const command = { method: "list" };
          const result = await this.execute(command);
          expectOk(command, result);
          return result.tabs ?? [];
      }
      async list() {
          return (await this.summaries()).map((summary) => ({
              id: summary.tabId,
              viewport: { ...summary.viewport },
              ...(summary.active ? { active: true } : {}),
              ...(summary.title ? { title: summary.title } : {}),
              ...(summary.url ? { url: summary.url } : {}),
          }));
      }
      async selected() {
          const summaries = await this.summaries();
          const selected = summaries.find((summary) => summary.active === true) ?? summaries.at(-1);
          return selected ? this.tab(selected) : undefined;
      }
      async get(tabId) {
          const summary = (await this.summaries()).find((candidate) => candidate.tabId === tabId);
          if (!summary) {
              throw new BrowserCommandError({ method: "list" }, {
                  ok: false,
                  elapsedMs: 0,
                  error: { code: "backend_unavailable", message: `Browser tab '${tabId}' is unavailable` },
              }, "backend_unavailable");
          }
          const command = { method: "activateTab", tabId };
          const result = await this.execute(command);
          const activated = expectPayload(command, result, result.tab, "tab");
          return this.tab(activated);
      }
      async new() {
          const command = { method: "newTab" };
          const result = await this.execute(command);
          const summary = expectPayload(command, result, result.tab, "tab");
          return this.tab(summary);
      }
      /**
       * open(url) 的复用入口：按 URL 匹配已有 agent-owned tab，命中则激活（activateTab，
       * 用户立即看到该 tab）并返回，未命中返回 undefined。list/activate 的失败向调用方抛出，
       * 由 open() 统一降级为 newTab，复用链路绝不阻断任务。
       */
      async reuse(url) {
          const summaries = await this.summaries();
          const matched = selectTabForUrl(url, summaries);
          if (!matched)
              return undefined;
          const command = { method: "activateTab", tabId: matched.tabId };
          const result = await this.execute(command);
          const activated = expectPayload(command, result, result.tab, "tab");
          return this.tab(activated);
      }
      async finalize(options = {}) {
          const keep = (options.keep ?? []).map(({ tab, status }) => ({
              tabId: typeof tab === "string" ? tab : tab.id,
              status,
          }));
          const command = { method: "finalizeTabs", keep };
          expectOk(command, await this.execute(command));
      }
  }
  class BrowserUser {
      execute;
      wrapTab;
      capabilities;
      readCapabilityDocumentation;
      constructor(execute, wrapTab, capabilities = [], readCapabilityDocumentation = () => "") {
          this.execute = execute;
          this.wrapTab = wrapTab;
          this.capabilities = capabilities;
          this.readCapabilityDocumentation = readCapabilityDocumentation;
      }
      async openTabs() {
          const command = { method: "listUserTabs" };
          const result = expectOk(command, await this.execute(command));
          return result.userTabs ?? [];
      }
      async claimTab(tab) {
          const command = {
              method: "claimTab",
              tabId: typeof tab === "string" ? tab : tab.id,
          };
          const result = await this.execute(command);
          const summary = expectPayload(command, result, result.tab, "tab");
          return this.wrapTab(new Tab(this.execute, summary.tabId, summary, this.capabilities, this.readCapabilityDocumentation));
      }
      async history(_options = {}) {
          // IAB 没有 Chromium History provider。该 member 会由 IAB manifest override 隐藏；保留方法
          // 只用于未来 extension backend 复用同一对象类型，避免当前 backend 伪造历史记录。
          throw new Error("Browser history is unavailable for the iab backend");
      }
  }
  class Browser {
      readDocumentation;
      tabs;
      user;
      capabilities;
      defaultTab;
      info;
      execute;
      policy;
      runtimeObject;
      constructor(info, execute, readDocumentation, manifest, assertAvailable = () => undefined) {
          this.readDocumentation = readDocumentation;
          this.info = info;
          this.policy = new BrowserApiPolicy(manifest, info);
          this.execute = (command) => execute(this.info.id, this.info.generation, command);
          const capabilityDocumentation = (name) => this.readDocumentation(name, this.info);
          const wrapTab = (tab) => createBrowserApiProxy(tab.applyPlaywrightPolicy(this.policy), "Tab", this.policy);
          this.capabilities = new BrowserCapabilityCollection(() => this.info.capabilities.browser ?? [], capabilityDocumentation, this.execute, assertAvailable);
          this.tabs = createBrowserApiProxy(new BrowserTabs(this.execute, wrapTab, this.info.capabilities.tab ?? [], capabilityDocumentation), "Tabs", this.policy);
          this.user = createBrowserApiProxy(new BrowserUser(this.execute, wrapTab, this.info.capabilities.tab ?? [], capabilityDocumentation), "BrowserUser", this.policy);
          this.defaultTab = wrapTab(new Tab(this.execute, undefined, undefined, this.info.capabilities.tab ?? [], capabilityDocumentation));
          this.runtimeObject = createBrowserApiProxy(this, "Browser", this.policy);
      }
      get browserId() {
          return this.info.id;
      }
      get type() {
          return this.info.type;
      }
      get generation() {
          return this.info.generation;
      }
      /** @deprecated 迁移兼容；新代码使用 browserId。 */
      get id() {
          return this.browserId;
      }
      /** @deprecated 迁移兼容；新代码使用 descriptor.type。 */
      get backend() {
          return this.type;
      }
      get default() {
          return this.defaultTab;
      }
      async documentation() {
          return this.readDocumentation(undefined, this.info);
      }
      async nameSession(name) {
          if (!name.trim())
              throw new Error("browser.nameSession requires a non-empty name");
          const command = { method: "nameSession", name };
          expectOk(command, await this.execute(command));
      }
      /** registry refresh 后保留对象 identity，同时更新 capability/metadata。 */
      updateInfo(info) {
          this.info = info;
          this.policy.updateDescriptor(info);
      }
      executeCommand(command) {
          return this.execute(command);
      }
      createTab(tabId) {
          return createBrowserApiProxy(new Tab(this.execute, tabId, undefined, this.info.capabilities.tab ?? [], (name) => this.readDocumentation(name, this.info)), "Tab", this.policy);
      }
      asRuntimeObject() {
          return this.runtimeObject;
      }
  }
  const OPEN_DEFAULT_OPTIONS = {
      device: ["emulation", "applyDevicePreset"],
      userAgent: ["emulation", "emulation"],
      deviceMetrics: ["emulation", "emulation"],
      touch: ["emulation", "emulation"],
      networkThrottle: ["throttle", "setNetworkThrottle"],
      blockList: ["blocking", "blocking"],
      watchNetwork: ["network", "network"],
  };
  function openDefaultUnsupported(option, capability) {
      return new BrowserCommandError({ method: "open" }, {
          ok: false,
          elapsedMs: 0,
          error: { code: "capability_unsupported", message: `Browser capability '${capability}' is unavailable for open option '${option}'` },
      }, "capability_unsupported");
  }
  /** open() defaults for emulation/throttle/blocking/network watch; applied before the first goto. */
  async function applyOpenDefaults(tab, options) {
      for (const [option, [capability, member]] of Object.entries(OPEN_DEFAULT_OPTIONS)) {
          if (options[option] === undefined) continue;
          if (tab[member] === undefined) throw openDefaultUnsupported(option, capability);
      }
      if (options.device !== undefined) await tab.applyDevicePreset(options.device);
      if (options.deviceMetrics !== undefined) await tab.emulation.setDeviceMetrics(options.deviceMetrics);
      if (options.userAgent !== undefined) await tab.emulation.setUserAgent(options.userAgent);
      if (options.touch !== undefined) await tab.emulation.setTouch(options.touch);
      if (options.networkThrottle !== undefined) await tab.setNetworkThrottle(options.networkThrottle);
      if (options.blockList !== undefined) {
          if (typeof options.blockList === "string") await tab.blocking.usePreset(options.blockList);
          else await tab.blocking.set(options.blockList);
      }
      if (options.watchNetwork) await tab.network.enable(options.watchNetwork === true ? {} : options.watchNetwork);
  }
  class BrowsersFacade {
      assertAvailable;
      transport;
      readDocumentation;
      manifest;
      browsers = new Map();
      runtimeObject;
      constructor(transport, options = {}) {
          const assertAvailable = options.assertAvailable ?? (() => undefined);
          this.assertAvailable = assertAvailable;
          // Browser 对象是持久引用，内核 reset 后旧绑定必须失效。guard 必须包住持久对象的每次
          // transport/doc 调用，不能只在初始化时判断。
          this.transport = {
              list: async () => {
                  assertAvailable();
                  return await transport.list();
              },
              execute: async (browserId, browserGeneration, command) => {
                  assertAvailable();
                  return await transport.execute(browserId, browserGeneration, command);
              },
          };
          this.manifest = loadBrowserApiManifest(options.documentationRoot);
          this.readDocumentation = (name, descriptor) => {
              assertAvailable();
              return loadBrowserDocumentation(options.documentationRoot, name, descriptor);
          };
          const topLevelPolicy = new BrowserApiPolicy(this.manifest, {
              id: "browser-client",
              generation: 0,
              type: "iab",
              name: "Browser client",
              capabilities: {},
          });
          this.runtimeObject = createBrowserApiProxy(this, "Browsers", topLevelPolicy, {
              hideUnknown: true,
          });
      }
      asRuntimeObject() {
          return this.runtimeObject;
      }
      async listAvailable() {
          return await this.transport.list();
      }
      async list() {
          return (await this.listAvailable()).map(({ generation: _generation, ...descriptor }) => descriptor);
      }
      async get(idOrType) {
          const infos = await this.listAvailable();
          const info = infos.find((candidate) => candidate.id === idOrType) ??
              infos.find((candidate) => candidate.type === idOrType);
          if (!info) {
              const available = infos.map((candidate) => `${candidate.type}:${candidate.id}`).join(", ");
              throw new BrowserCommandError({ method: "list" }, {
                  ok: false,
                  elapsedMs: 0,
                  error: {
                      code: "backend_unavailable",
                      message: `Browser backend '${idOrType}' is unavailable${available ? `; available: ${available}` : ""}`,
                  },
              }, "backend_unavailable");
          }
          return this.browserFor(info);
      }
      async getDefault() {
          const info = selectDefaultBrowser(await this.listAvailable());
          if (!info) {
              return this.get("__no_browser_backend__");
          }
          return this.browserFor(info);
      }
      async getForUrl(url) {
          const infos = await this.listAvailable();
          if (infos.length === 0) {
              return this.get("__no_browser_backend__");
          }
          if (infos.length === 1) {
              return this.browserFor(infos[0]);
          }
          const tabsByBrowserId = new Map();
          await Promise.all(infos.map(async (info) => {
              try {
                  const tabs = await this.browserFor(info).tabs.list();
                  tabsByBrowserId.set(info.id, tabs.flatMap((tab) => (tab.url ? [tab.url] : [])));
              }
              catch {
                  tabsByBrowserId.set(info.id, []);
              }
          }));
          return this.browserFor(selectBrowserForUrl(infos, url, tabsByBrowserId));
      }
      async open(url, options = {}) {
          const browser = await this.getDefault();
          const applyDefaults = (tab) => applyOpenDefaults(tab, options);
          if (url && options.reuseTab !== false) {
              // 已知问题：模型每次 open() 都新开 tab，任务结束后内置浏览器堆满标签页。
              // 默认按 URL 复用已有 agent-owned tab（tabs.list 只含本 scope 的 owned tabs，
              // 不会误接管用户 tab）：激活给用户并在原地 goto 刷新；复用链路任何失败都
              // 降级 newTab。需要并排独立 tab 时模型可显式传 reuseTab: false。
              const reusable = await browser.tabs.reuse(url).catch(() => undefined);
              if (reusable) {
                  await applyDefaults(reusable);
                  await reusable.goto(url);
                  return reusable;
              }
          }
          const tab = await browser.tabs.new();
          await applyDefaults(tab);
          if (url) {
              await tab.goto(url);
          }
          return tab;
      }
      async current() {
          const browser = await this.getDefault();
          return (await browser.tabs.selected()) ?? browser.tabs.new();
      }
      async listTabs() {
          const browser = await this.getDefault();
          // 兼容 listTabs 只枚举 binding，不能逐个调用 tabs.get()；get 现在有显式激活语义，
          // 批量 get 会依次抢占 active tab，且并发执行时最终选中项不确定。
          return (await browser.tabs.list()).map((tab) => browser.createTab(tab.id));
      }
      tab(tabId) {
          // 兼容入口仍需冻结创建时选中的 browser；不能在每条命令时重跑 default，
          // 否则 backend 上下线后同一个 tabId 可能被错误发送到另一连接。
          const browser = this.getDefault();
          return new Tab(async (command) => (await browser).executeCommand(command), tabId);
      }
      documentation(name) {
          return this.readDocumentation(name);
      }
      browserFor(info) {
          const existing = this.browsers.get(info.id);
          if (existing && existing.raw.generation === info.generation) {
              existing.raw.updateInfo(info);
              return existing.runtime;
          }
          const raw = new Browser(info, this.transport.execute, this.readDocumentation, this.manifest, this.assertAvailable);
          const runtime = raw.asRuntimeObject();
          this.browsers.set(info.id, { raw, runtime });
          return runtime;
      }
  }

  // ---------- index.ts (setupBrowserRuntime) ----------
  function setupBrowserRuntime(opts) {
    opts.assertAvailable?.();
    const agent = (opts.globals.agent ??= {});
    agent.browsers = new BrowsersFacade(opts.transport, {
      documentationRoot: opts.documentationRoot,
      assertAvailable: opts.assertAvailable,
    }).asRuntimeObject();
    const previousDocumentation = agent.documentation;
    const previousGet = previousDocumentation?.get;
    agent.documentation = Object.freeze({
      get: async (name) => {
        opts.assertAvailable?.();
        if (!name) throw new TypeError("agent.documentation.get requires a document name");
        if (name === "computer-use" && previousGet) return await previousGet(name);
        return loadBrowserDocumentation(opts.documentationRoot, name);
      },
    });
  }

  // ---------- installer (buildInjectedGlobals binding) ----------
  const hostTransport = {
    list: async () => JSON.parse(await host.list()),
    execute: async (browserId, browserGeneration, command) =>
      JSON.parse(await host.execute(browserId, browserGeneration, JSON.stringify(command))),
  };
  setupBrowserRuntime({
    globals: globalThis,
    transport: hostTransport,
    documentationRoot: host.documentationRoot || undefined,
    assertAvailable: () => host.assertFresh(),
  });
  globalThis.setupBrowserRuntime = setupBrowserRuntime;
})();
