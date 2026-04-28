import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import type { BtDevice, RadioState } from "./types";

const $ = <T extends HTMLElement>(sel: string) =>
  document.querySelector(sel) as T;

const listEl = $("#device-list") as HTMLUListElement;
const searchEl = $("#search") as HTMLInputElement;
const statusEl = $("#status-text") as HTMLSpanElement;
const refreshBtn = $("#refresh-btn") as HTMLButtonElement;
const radioDot = $("#radio-dot") as HTMLSpanElement;
const forceA2dp = $("#force-a2dp") as HTMLInputElement;

let devices: BtDevice[] = [];
let busy = false;

const ICONS: Record<BtDevice["kind"], string> = {
  headphones: "🎧",
  speaker: "🔊",
  phone: "📱",
  keyboard: "⌨️",
  mouse: "🖱️",
  generic: "📶",
};

function setStatus(text: string) {
  statusEl.textContent = text;
}

function render() {
  const q = searchEl.value.trim().toLowerCase();
  const filtered = q
    ? devices.filter((d) => d.name.toLowerCase().includes(q))
    : devices;

  if (filtered.length === 0) {
    listEl.innerHTML = `<li class="empty">${
      devices.length === 0 ? "未发现已配对设备" : "无匹配结果"
    }</li>`;
    return;
  }

  // Sort: connected first, then by name
  filtered.sort((a, b) => {
    if (a.status === b.status) return a.name.localeCompare(b.name);
    return a.status === "connected" ? -1 : 1;
  });

  listEl.innerHTML = filtered
    .map((d) => {
      const connected = d.status === "connected";
      return `
      <li class="device ${connected ? "connected" : ""}" data-id="${escape(
        d.id,
      )}" data-addr="${d.address}">
        <div class="icon">${ICONS[d.kind] ?? ICONS.generic}</div>
        <div class="meta">
          <div class="name">${escapeHtml(d.name)}</div>
          <div class="sub">
            <span class="badge ${connected ? "" : "off"}">${
              connected ? "已连接" : "未连接"
            }</span>
            <span>${d.is_classic ? "Classic" : "BLE"}</span>
          </div>
        </div>
        <button class="cta ${connected ? "secondary" : ""}" data-action="${
          connected ? "disconnect" : "connect"
        }">
          ${connected ? "断开" : "连接"}
        </button>
      </li>`;
    })
    .join("");
}

function escapeHtml(s: string) {
  return s
    .replace(/&/g, "&amp;")
    .replace(/</g, "&lt;")
    .replace(/>/g, "&gt;")
    .replace(/"/g, "&quot;");
}

async function refresh() {
  if (busy) return;
  busy = true;
  setStatus("扫描已配对设备…");
  try {
    devices = await invoke<BtDevice[]>("list_devices");
    render();
    setStatus(`发现 ${devices.length} 台已配对设备`);
  } catch (e) {
    setStatus(`错误：${e}`);
  } finally {
    busy = false;
  }
}

async function refreshRadio() {
  try {
    const r = await invoke<RadioState>("get_radio_state");
    radioDot.classList.toggle("on", r.on);
    radioDot.classList.toggle("off", r.available && !r.on);
  } catch {
    /* noop */
  }
}

listEl.addEventListener("click", async (ev) => {
  const target = ev.target as HTMLElement;
  const btn = target.closest("button.cta") as HTMLButtonElement | null;
  if (!btn) return;
  const li = btn.closest("li.device") as HTMLLIElement;
  const addr = li.dataset.addr!;
  const action = btn.dataset.action!;
  btn.disabled = true;
  setStatus(`${action === "connect" ? "连接" : "断开"} ${addr}…`);
  try {
    if (action === "connect") {
      await invoke("connect_device", {
        address: addr,
        forceA2dp: forceA2dp.checked,
      });
    } else {
      await invoke("disconnect_device", { address: addr });
    }
    await refresh();
  } catch (e) {
    setStatus(`失败：${e}`);
  } finally {
    btn.disabled = false;
  }
});

refreshBtn.addEventListener("click", () => refresh());
searchEl.addEventListener("input", () => render());

// Re-render when backend reports device changes
listen<BtDevice[]>("devices-updated", (ev) => {
  devices = ev.payload;
  render();
});

listen<RadioState>("radio-updated", (ev) => {
  radioDot.classList.toggle("on", ev.payload.on);
  radioDot.classList.toggle("off", ev.payload.available && !ev.payload.on);
});

(async function init() {
  await Promise.all([refreshRadio(), refresh()]);
})();
