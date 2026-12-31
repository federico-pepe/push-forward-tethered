// The one file that knows Tauri. All other files call these.

const { invoke } = window.__TAURI__.core;

export const look = () => invoke("look");
export const about = () => invoke("about");
export const connect = (pair, how) => invoke("connect", { pair, how });
export const disconnect = (number) => invoke("disconnect", { number });
export const start = (number, id) => invoke("start", { number, id });
export const stop = (number) => invoke("stop", { number });
export const keepUserMode = (number, on) => invoke("keep_user_mode", { number, on });
export const useSockets = (number, sockets) => invoke("use_sockets", { number, sockets });
export const identify = (which) => invoke("identify", { which });
export const openMirror = (number) => invoke("open_mirror", { number });
export const record = (number, name) => invoke("record", { number, name });
export const stopRecording = (number) => invoke("stop_recording", { number });
export const shop = () => invoke("shop");
export const install = (id, replace) => invoke("install", { id, replace });
export const chooseAndInstall = (folder) => invoke("choose_and_install", { folder });
export const installAgain = () => invoke("install_again");
export const uninstall = (id) => invoke("uninstall", { id });
export const setCheck = (on) => invoke("set_check", { on });
export const log = (seen) => invoke("log", { seen });
export const licenses = () => invoke("licenses");
export const openPage = (address) => invoke("open_page", { address });

export const onNews = (then) => window.__TAURI__.event.listen("news", then);

// A PNG and its number, or null: nothing new for a second.
export async function picture(number, since) {
  const all = await invoke("picture", { number, since });
  if (all.byteLength < 8) return null;
  const since2 = Number(new DataView(all).getBigUint64(0));
  return { since: since2, png: new Blob([new Uint8Array(all, 8)], { type: "image/png" }) };
}
