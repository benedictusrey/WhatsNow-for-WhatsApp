// WhatsNow — authored and maintained solely by @benedictusrey.
const invoke = window.__TAURI__?.core?.invoke ?? (async (command) => {
  if (command === "get_lock_status") {
    return { biometric_enabled: false, biometric_label: "" };
  }
  throw new Error("WhatsNow lock controls require the desktop runtime.");
});
const pwd = document.getElementById("password");
const errEl = document.getElementById("error");

let busy = false;

async function tryUnlock() {
  if (busy) return;
  const password = pwd.value;
  if (!password) { errEl.textContent = "Enter your password."; return; }
  busy = true;
  document.getElementById("unlock").disabled = true;
  errEl.textContent = "";
  try {
    const ok = await invoke("unlock_password", { password });
    if (!ok) {
      errEl.textContent = "Wrong password.";
      pwd.value = "";
      pwd.focus();
    }
  } catch (e) {
    errEl.textContent = String(e);
  } finally {
    busy = false;
    document.getElementById("unlock").disabled = false;
  }
}

// The password stays usable while the system prompt is open.
async function tryBiometric() {
  const button = document.getElementById("biometric");
  if (button.disabled) return;
  button.disabled = true;
  errEl.textContent = "";
  try {
    const ok = await invoke("unlock_biometric");
    if (!ok) errEl.textContent = "Biometric authentication failed — enter your password.";
  } catch (e) {
    errEl.textContent = String(e);
  } finally {
    button.disabled = false;
  }
}

async function init() {
  // Rust stamped the saved theme before the first paint.
  window.WhatsNowTheme.apply(document, document.documentElement.dataset.themeChoice);
  document.getElementById("unlock").addEventListener("click", tryUnlock);
  pwd.addEventListener("keydown", (e) => { if (e.key === "Enter") tryUnlock(); });

  const bio = document.getElementById("biometric");
  bio.addEventListener("click", tryBiometric);

  document.getElementById("reset").addEventListener("click", async (e) => {
    e.preventDefault();
    const ok = confirm(
      "Reset WhatsNow?\n\nThis logs out ALL accounts and removes the app lock. " +
      "You will need to re-scan the WhatsApp QR code. Your chats stay on your phone."
    );
    if (!ok) return;
    try {
      await invoke("reset_app_lock");
    } catch (err) {
      errEl.textContent = String(err);
    }
  });

  try {
    const s = await invoke("get_lock_status");
    if (s.biometric_enabled) {
      bio.textContent = "Use " + (s.biometric_label || "biometrics");
      bio.hidden = false;
      tryBiometric(); // auto-prompt on load
    }
  } catch (_) {
    // status unavailable — password still works
  }
  pwd.focus();
}

window.addEventListener("DOMContentLoaded", init);
