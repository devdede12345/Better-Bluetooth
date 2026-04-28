import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";

interface PopupPayload {
  address: string;
  name: string;
  rssi: number | null;
}

const nameEl = document.getElementById("popup-name") as HTMLDivElement;
const metaEl = document.getElementById("popup-meta") as HTMLDivElement;
const ctaEl = document.getElementById("popup-connect") as HTMLButtonElement;

let current: PopupPayload | null = null;

listen<PopupPayload>("popup-show", (ev) => {
  current = ev.payload;
  nameEl.textContent = current.name;
  metaEl.textContent =
    current.rssi !== null
      ? `就近发现 · RSSI ${current.rssi}`
      : "就近发现";
});

ctaEl.addEventListener("click", async () => {
  const cur = current;
  if (!cur) return;
  ctaEl.disabled = true;
  try {
    await invoke("connect_device", {
      address: cur.address,
      forceA2dp: true,
    });
    await getCurrentWindow().hide();
  } catch (e) {
    metaEl.textContent = `失败：${e}`;
  } finally {
    ctaEl.disabled = false;
  }
});

// Auto-hide after 8 seconds of inactivity
let hideTimer: number | undefined;
listen("popup-show", () => {
  if (hideTimer) window.clearTimeout(hideTimer);
  hideTimer = window.setTimeout(() => {
    void getCurrentWindow().hide();
  }, 8000);
});
