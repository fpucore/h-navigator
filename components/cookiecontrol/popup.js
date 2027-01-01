const SNAPSHOT_KEY = "cookieSnapshot";
const SETTINGS_KEY = "cookieKeepSettings";
const LAST_RESTORE_KEY = "lastRestoreLog";

const countEl = document.getElementById("cookie-count");
const lastSavedEl = document.getElementById("last-saved");
const lastRestoreEl = document.getElementById("last-restore");
const autoEl = document.getElementById("auto-snapshot");
const domainEl = document.getElementById("domain-list");
const saveDomainsBtn = document.getElementById("save-domains");
const snapshotBtn = document.getElementById("snapshot-btn");
const restoreBtn = document.getElementById("restore-btn");
const msgEl = document.getElementById("message");
const badgeEl = document.getElementById("status-badge");

function formatTime(ts) {
  if (!ts) return "Never";
  return new Date(ts).toLocaleString();
}

function showMessage(text, isError = false) {
  msgEl.textContent = text;
  msgEl.style.color = isError ? "#b91c1c" : "#065f46";
}

async function refreshUI() {
  const data = await chrome.storage.local.get([SNAPSHOT_KEY, SETTINGS_KEY, LAST_RESTORE_KEY]);
  const snapshot = data[SNAPSHOT_KEY];
  const settings = data[SETTINGS_KEY] || { autoSnapshot: true, domains: [] };
  const restoreLog = data[LAST_RESTORE_KEY];

  countEl.textContent = snapshot ? String(snapshot.count || 0) : "0";
  lastSavedEl.textContent = snapshot ? formatTime(snapshot.savedAt) : "Never";
  lastRestoreEl.textContent = restoreLog
    ? `${restoreLog.restored} restored, ${restoreLog.failed} failed`
    : "Never";
  autoEl.checked = settings.autoSnapshot !== false;
  domainEl.value = Array.isArray(settings.domains) ? settings.domains.join("\n") : "";
  badgeEl.textContent = autoEl.checked ? "Active" : "Paused";
  badgeEl.style.fontWeight = "bold";
}

autoEl.addEventListener("change", async () => {
  const data = await chrome.storage.local.get(SETTINGS_KEY);
  const settings = data[SETTINGS_KEY] || { autoSnapshot: true, domains: [] };
  settings.autoSnapshot = autoEl.checked;
  await chrome.storage.local.set({ [SETTINGS_KEY]: settings });
  badgeEl.textContent = settings.autoSnapshot ? "Active" : "Paused";
  badgeEl.style.fontWeight = "bold";
  showMessage(settings.autoSnapshot ? "Auto-snapshot enabled." : "Auto-snapshot paused.");
});

saveDomainsBtn.addEventListener("click", async () => {
  const domains = domainEl.value
    .split("\n")
    .map((line) => line.trim())
    .filter(Boolean);

  const data = await chrome.storage.local.get(SETTINGS_KEY);
  const settings = data[SETTINGS_KEY] || { autoSnapshot: true, domains: [] };
  settings.domains = domains;
  await chrome.storage.local.set({ [SETTINGS_KEY]: settings });
  showMessage(
    domains.length
      ? `Saved ${domains.length} domain(s).`
      : "Filter cleared (protecting all domains)."
  );
});

snapshotBtn.addEventListener("click", async () => {
  const res = await chrome.runtime.sendMessage({ type: "SNAPSHOT_NOW" });
  if (res?.ok) {
    await refreshUI();
    showMessage(`Saved ${res.count} cookies.`);
  } else {
    showMessage(res?.error || "Snapshot failed.", true);
  }
});

restoreBtn.addEventListener("click", async () => {
  const res = await chrome.runtime.sendMessage({ type: "RESTORE_NOW", overwrite: false });
  if (res?.ok) {
    await refreshUI();
    showMessage(`Restored ${res.restored}, skipped ${res.skipped}, failed ${res.failed}.`);
  } else {
    showMessage(res?.error || "Restore failed.", true);
  }
});

refreshUI();
