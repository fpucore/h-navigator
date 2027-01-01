const SNAPSHOT_KEY = "cookieSnapshot";
const BACKUP_SNAPSHOT_KEY = "cookieSnapshotBackup";
const LAST_RESTORE_KEY = "lastRestoreLog";
const SETTINGS_KEY = "cookieKeepSettings";
const ALARM_NAME = "cookieKeepBackup";

const DEFAULT_SETTINGS = {
  autoSnapshot: true,
  overwriteOnStartup: false,
  domains: [] // Empty = protect all domains; otherwise e.g. ["example.com", "mybank.org"]
};

let isRestoring = false;
let debounceTimer = null;

async function getSettings() {
  const data = await chrome.storage.local.get(SETTINGS_KEY);
  return { ...DEFAULT_SETTINGS, ...(data[SETTINGS_KEY] || {}) };
}

function normalizeDomain(raw) {
  return raw
    .trim()
    .toLowerCase()
    .replace(/^https?:\/\//, "")
    .replace(/\/.*$/, "")
    .replace(/^\./, "");
}

function domainMatches(cookieDomain, allowlist) {
  if (!allowlist || allowlist.length === 0) return true;
  const cd = cookieDomain.toLowerCase().replace(/^\./, "");
  return allowlist.some((d) => {
    const target = normalizeDomain(d);
    return target && (cd === target || cd.endsWith("." + target));
  });
}

function buildUrl(cookie) {
  const scheme = cookie.secure ? "https://" : "http://";
  const host = cookie.domain.startsWith(".") ? cookie.domain.slice(1) : cookie.domain;
  return `${scheme}${host}${cookie.path || "/"}`;
}

async function takeSnapshot(reason = "manual") {
  const settings = await getSettings();
  const allCookies = await chrome.cookies.getAll({});
  const filtered = allCookies.filter((c) => domainMatches(c.domain, settings.domains));

  // Guard against auto-snapshot wiping out a good snapshot right after a logout/clear.
  if (reason === "change" || reason === "alarm") {
    const prevData = await chrome.storage.local.get(SNAPSHOT_KEY);
    const prev = prevData[SNAPSHOT_KEY];
    if (prev && prev.count > 10 && filtered.length < prev.count * 0.5) {
      console.warn(
        "CookieKeep skipped auto-snapshot: cookie count dropped sharply",
        prev.count,
        "->",
        filtered.length
      );
      return prev;
    }
    if (prev) {
      await chrome.storage.local.set({ [BACKUP_SNAPSHOT_KEY]: prev });
    }
  }

  const snapshot = {
    savedAt: Date.now(),
    reason,
    count: filtered.length,
    cookies: filtered.map((c) => ({
      name: c.name,
      value: c.value,
      domain: c.domain,
      hostOnly: c.hostOnly,
      path: c.path,
      secure: c.secure,
      httpOnly: c.httpOnly,
      sameSite: c.sameSite,
      expirationDate: c.expirationDate,
      storeId: c.storeId,
      partitionKey: c.partitionKey
    }))
  };

  await chrome.storage.local.set({ [SNAPSHOT_KEY]: snapshot });
  return snapshot;
}

async function restoreSnapshot({ overwrite = false } = {}) {
  if (isRestoring) return { restored: 0, skipped: 0, failed: 0 };
  isRestoring = true;

  let restored = 0;
  let skipped = 0;
  let failed = 0;

  try {
    const data = await chrome.storage.local.get(SNAPSHOT_KEY);
    const snapshot = data[SNAPSHOT_KEY];
    if (!snapshot || !Array.isArray(snapshot.cookies)) {
      return { restored, skipped, failed };
    }

    const settings = await getSettings();
    const shouldOverwrite = Boolean(overwrite) || Boolean(settings.overwriteOnStartup);
    const nowSeconds = Date.now() / 1000;

    for (const c of snapshot.cookies) {
      if (!domainMatches(c.domain, settings.domains)) {
        skipped++;
        continue;
      }

      if (typeof c.expirationDate === "number" && c.expirationDate <= nowSeconds) {
        skipped++;
        continue;
      }

      const url = buildUrl(c);

      if (!shouldOverwrite) {
        try {
          const getDetails = { url, name: c.name, storeId: c.storeId };
          if (c.partitionKey) getDetails.partitionKey = c.partitionKey;
          const existing = await chrome.cookies.get(getDetails);
          if (existing) {
            skipped++;
            continue;
          }
        } catch {
          // Proceed to attempt restore if lookup fails
        }
      }

      const setDetails = {
        url,
        name: c.name,
        value: c.value,
        path: c.path || "/",
        secure: c.secure,
        httpOnly: c.httpOnly,
        sameSite: c.sameSite,
        storeId: c.storeId
      };

      if (!c.hostOnly && c.domain) setDetails.domain = c.domain;
      if (typeof c.expirationDate === "number") setDetails.expirationDate = c.expirationDate;
      if (c.partitionKey) setDetails.partitionKey = c.partitionKey;

      try {
        await chrome.cookies.set(setDetails);
        restored++;
      } catch (err) {
        failed++;
        console.warn(`CookieKeep failed to restore ${c.name} (${c.domain}):`, err);
      }
    }

    await chrome.storage.local.set({
      [LAST_RESTORE_KEY]: {
        time: new Date().toISOString(),
        overwrite: shouldOverwrite,
        restored,
        skipped,
        failed
      }
    });
  } finally {
    isRestoring = false;
  }

  return { restored, skipped, failed };
}

function scheduleSnapshot() {
  clearTimeout(debounceTimer);
  debounceTimer = setTimeout(() => {
    takeSnapshot("change").catch((err) => console.warn("CookieKeep snapshot error:", err));
  }, 2000);
}

// Setup periodic backup alarm on install/startup
async function ensureAlarm() {
  const existing = await chrome.alarms.get(ALARM_NAME);
  if (!existing) {
    chrome.alarms.create(ALARM_NAME, { periodInMinutes: 5 });
  }
}

chrome.runtime.onInstalled.addListener(async () => {
  const data = await chrome.storage.local.get(SETTINGS_KEY);
  if (!data[SETTINGS_KEY]) {
    await chrome.storage.local.set({ [SETTINGS_KEY]: DEFAULT_SETTINGS });
  }
  await ensureAlarm();
  await takeSnapshot("install");
});

chrome.runtime.onStartup.addListener(async () => {
  await ensureAlarm();
  await restoreSnapshot({ overwrite: false });
});

chrome.alarms.onAlarm.addListener(async (alarm) => {
  if (alarm.name !== ALARM_NAME) return;
  const settings = await getSettings();
  if (settings.autoSnapshot) {
    await takeSnapshot("alarm");
  }
});

chrome.cookies.onChanged.addListener(async () => {
  if (isRestoring) return;
  const settings = await getSettings();
  if (!settings.autoSnapshot) return;
  scheduleSnapshot();
});

// Handle messages from popup.js
chrome.runtime.onMessage.addListener((message, _sender, sendResponse) => {
  (async () => {
    if (message.type === "SNAPSHOT_NOW") {
      const snap = await takeSnapshot("manual");
      sendResponse({ ok: true, count: snap.count, savedAt: snap.savedAt });
    } else if (message.type === "RESTORE_NOW") {
      const result = await restoreSnapshot({ overwrite: Boolean(message.overwrite) });
      sendResponse({ ok: true, ...result });
    } else {
      sendResponse({ ok: false, error: "Unknown message type" });
    }
  })().catch((err) => {
    sendResponse({ ok: false, error: String(err) });
  });
  return true; // keep channel open for async response
});
