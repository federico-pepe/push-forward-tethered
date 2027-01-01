// The page. The app says "news", then we ask for all and draw what is new.
import * as app from "./calls.js";

const $ = (id) => document.getElementById(id);

// Text of add-ons and of the catalog comes in only as text.
function el(tag, props, ...inside) {
  const e = document.createElement(tag);
  for (const [name, value] of Object.entries(props ?? {})) {
    if (name.startsWith("on")) e.addEventListener(name.slice(2), value);
    else if (name === "key") e.dataset.key = value;
    else if (name in e) e[name] = value;
    else e.setAttribute(name, value);
  }
  e.append(...inside.flat().filter((i) => i !== null && i !== undefined && i !== false));
  return e;
}

function say(text, bad = false) {
  // a dialog lies over the first one
  for (const line of [$("status"), ...document.querySelectorAll(".note")]) {
    line.textContent = text;
    line.classList.toggle("bad", bad);
  }
}

// Each click goes through here: an error is always shown.
async function act(call, done) {
  try {
    const answer = await call();
    if (done) say(done);
    return answer;
  } catch (why) {
    say(String(why), true);
    // a checkbox shows what was not done
    shown = "";
    refresh();
  }
}

const version = (v) => (v ? "v" + v.replace(/^v/i, "") : "");

// ---- What there is ----

let now = null;
let shown = "";
// a new page under the mouse would lose the click
let held = false;
let late = false;
// what we keep from one drawing to the next
const screens = new Map();
const closed = new Set();
const opened = new Set();
const userMode = new Set();
const picked = { screen: null, controls: null };
let dismissed = false;

let asking = false;
let again = false;
async function refresh() {
  if (asking) {
    again = true;
    return;
  }
  asking = true;
  try {
    do {
      again = false;
      now = await app.look();
      draw();
      if ($("log").open) await readLog();
    } while (again);
  } catch (why) {
    say(String(why), true);
  } finally {
    asking = false;
  }
}

addEventListener("pointerdown", () => (held = true));
for (const end of ["pointerup", "pointercancel", "blur"]) {
  addEventListener(end, released);
}
// Space presses a button when it goes up
addEventListener("keydown", (e) => (held ||= e.key === " "));
addEventListener("keyup", released);
function released() {
  held = false;
  // the click comes after this
  if (late) setTimeout(draw, 0);
}

function draw() {
  if (held) {
    late = true;
    return;
  }
  late = false;
  const { lines, ...rest } = now;
  const text = JSON.stringify(rest);
  if (text !== shown) {
    shown = text;
    redraw();
  }
}

function redraw() {
  const focus = document.activeElement?.dataset?.key;
  const main = $("main");
  const top = main.scrollTop;
  for (const [number, screen] of screens) {
    if (!now.pushes.some((p) => p.number === number)) {
      screen.over = true;
      screens.delete(number);
    }
  }
  const cards = [
    ...now.pushes.map(pushCard),
    ...now.free.map(freeCard),
    partsCard(),
    now.trouble && el("p", { className: "bad" }, "Cannot look for a Push: ", now.trouble),
  ].filter(Boolean);
  if (cards.length === 0) cards.push(nothing());
  if (now.pushes.length === 0) cards.push(addonsAlone());
  main.replaceChildren(...cards);
  main.scrollTop = top;
  if (focus) main.querySelector(`[data-key="${CSS.escape(focus)}"]`)?.focus();
  $("check").checked = now.check;
  $("new-app").hidden = !now.new_app || dismissed;
  if (now.new_app) {
    $("new-app").firstElementChild.textContent = `There is a new version: ${version(now.new_app.version)}`;
  }
  drawShelf();
}

const nothing = () =>
  el("div", { className: "empty" },
    el("h3", null, "No Push found"),
    el("p", { className: "dim" }, "Connect a Push 2 or a Push 3 with its USB cable, and switch it on."),
    el("p", { className: "dim" }, "Push 3 Standalone must be in controller mode."));

// Nothing to start them on, but they can go.
function addonsAlone() {
  const all = now.addons.filter((a) => !a.built_in);
  if (all.length + now.unusable.length === 0) return "";
  return el("section", { className: "card", "aria-label": "Installed add-ons" },
    el("h3", null, "Installed add-ons"),
    el("ul", null, all.map((a) => addonRow(null, a, false))),
    now.unusable.map((why) => el("p", { className: "dim" }, "Not usable: ", why)));
}

// ---- A connected Push ----

function mode(p) {
  if (p.phase === "starting") return "starts";
  if (p.phase === "ending") return "ends";
  if (p.keep_user_mode && !p.in_user_mode) return "Live has it. Press User on the Push";
  if (p.allow) return "no screen: Linux does not allow it yet";
  if (!p.has_screen) return "no screen: another program has it, or see Log";
  if (!p.has_live && !p.keep_user_mode) return "another program has the lights or the pads. User Mode helps";
  return p.in_user_mode ? "User Mode" : "";
}

function pushCard(p) {
  const n = p.number;
  const busy = p.phase === "ending";
  const name = now.pushes.length > 1 ? `${p.name} (${n})` : p.name;
  return el("section", { className: "card", "aria-label": name },
    el("div", { className: "row" },
      el("h3", null, name),
      el("span", { className: "grow dim" }, mode(p)),
      p.recording
        ? el("button", { key: `rec${n}`, className: "live", title: p.recording, onclick: () => act(() => app.stopRecording(n), "The recording is in " + p.recording) }, "Stop recording")
        : el("button", { key: `rec${n}`, disabled: busy, onclick: () => record(p) }, "Record"),
      el("button", { key: `web${n}`, disabled: !p.mirror, title: p.mirror ?? "", onclick: () => act(() => app.openMirror(n)) }, "Open in browser"),
      el("button", { key: `off${n}`, className: "away", disabled: busy, onclick: () => act(() => app.disconnect(n)) }, "Disconnect")),
    screenOf(n, name),
    p.allow && allow(p.allow, n),
    p.failed && el("p", { className: "bad" }, `${p.failed.name} does not run: ${p.failed.why}`),
    el("div", { className: "row" },
      el("label", { title: "Live and add-ons can then run together. User on the Push changes sides" },
        el("input", { key: `user${n}`, type: "checkbox", checked: p.keep_user_mode, disabled: busy, onchange: (e) => act(() => app.keepUserMode(n, e.target.checked)) }),
        "Keep Push in User Mode")),
    midi(p, busy),
    el("details", { open: !closed.has(n), ontoggle: (e) => (e.target.open ? closed.delete(n) : closed.add(n)) },
      el("summary", { key: `list${n}` }, "Add-ons"),
      el("ul", null, now.addons.map((a) => addonRow(p, a, busy)))),
    now.unusable.map((why) => el("p", { className: "dim" }, "Not usable: ", why)));
}

// On Linux without our .deb.
function allow(line, n) {
  const text = el("textarea", { key: `allow${n}`, className: "code", rows: 4, readOnly: true, value: line, "aria-label": "Line for a terminal" });
  const copy = () =>
    act(async () => {
      text.select();
      // the clipboard of the page is not there in each WebKitGTK
      if (!document.execCommand("copy")) await navigator.clipboard.writeText(line);
    }, "Copied");
  return el("div", null,
    el("p", null, "To use the screen, enter this line in a terminal. It asks for your password. Then plug the Push in again."),
    text,
    el("button", { key: `copy${n}`, onclick: copy }, "Copy"));
}

function midi(p, busy) {
  const n = p.number;
  const s = p.sockets;
  const box = (what, text) =>
    el("label", null,
      el("input", { key: what + n, type: "checkbox", checked: s[what], disabled: busy, onchange: (e) => act(() => app.useSockets(n, { ...s, [what]: e.target.checked })) }),
      text);
  return el("details", { open: opened.has(n), ontoggle: (e) => (e.target.open ? opened.add(n) : opened.delete(n)) },
    el("summary", { key: `midi${n}` }, "MIDI of add-ons"),
    el("div", { className: "row" },
      el("span", { className: "dim" },
        `Out: ${s?.midi_out ? "the MIDI Out of the Push" : p.midi_out}. In: ${s?.midi_in ? "the MIDI In of the Push" : p.midi_in}`)),
    s && el("div", { className: "row" },
      box("midi_out", "Use the MIDI Out of the Push"),
      box("midi_in", "Use the MIDI In of the Push")));
}

function addonRow(p, a, busy) {
  const n = p?.number ?? "";
  const on = p?.addon === a.id;
  const somewhere = now.pushes.some((o) => o.addon === a.id);
  const why = somewhere ? "Stop it first" : "";
  return el("li", { className: on ? "on" : "" },
    el("div", { className: "grow" },
      el("p", { title: a.name }, `${a.name} `, el("span", { className: "dim" }, a.built_in ? "" : version(a.version))),
      a.description && el("p", { className: "dim", title: a.description }, a.description)),
    a.update && el("button", { key: `up${n}${a.id}`, className: "new", disabled: somewhere || now.changing, title: why, onclick: () => install(a.id, a.name, true) }, `Update to ${version(a.update)}`),
    !a.built_in && el("button", { key: `del${n}${a.id}`, className: "away", disabled: somewhere || now.changing, title: why, onclick: () => uninstall(a) }, "Uninstall"),
    p && (on
      ? el("button", { key: `run${n}${a.id}`, disabled: busy, onclick: () => act(() => app.stop(n)) }, "Stop")
      : el("button", { key: `run${n}${a.id}`, disabled: busy, "aria-label": `Start ${a.name}`, onclick: () => act(() => app.start(n, a.id)) }, "Start")));
}

const wait = (ms) => new Promise((then) => setTimeout(then, ms));

// The same canvas for as long as the Push is connected.
function screenOf(number, name) {
  let screen = screens.get(number);
  if (!screen) {
    const canvas = el("canvas", { width: 960, height: 160 });
    canvas.setAttribute("role", "img");
    screen = { canvas, over: false };
    screens.set(number, screen);
    follow(number, screen);
  }
  screen.canvas.setAttribute("aria-label", `Screen of ${name}`);
  return screen.canvas;
}

async function follow(number, screen) {
  const pen = screen.canvas.getContext("2d");
  let since = 0;
  while (!screen.over) {
    if (document.hidden) {
      await wait(300);
      continue;
    }
    try {
      const next = await app.picture(number, since);
      if (next) {
        since = next.since;
        const image = await createImageBitmap(next.png);
        pen.drawImage(image, 0, 0);
        // 600 KB, 30 times a second
        image.close();
      }
    } catch {
      await wait(500);
    }
  }
}

function record(p) {
  const d = new Date();
  const two = (n) => String(n).padStart(2, "0");
  const day = `${d.getFullYear()}-${two(d.getMonth() + 1)}-${two(d.getDate())}`;
  const name = `${p.name} ${day} ${two(d.getHours())}.${two(d.getMinutes())}.${two(d.getSeconds())}.gif`;
  return act(async () => {
    if (await app.record(p.number, name)) say("Recording");
  });
}

// ---- A Push that is not connected ----

function freeCard(f) {
  const id = f.pair.screen;
  const how = () => ({ user_mode: userMode.has(id), sockets: f.sockets ?? {} });
  return el("section", { className: "card", "aria-label": f.name },
    el("div", { className: "row" },
      el("h3", null, f.name),
      el("span", { className: "grow dim" }, "not connected"),
      userBox(id),
      el("button", { key: `on${id}`, className: "main", onclick: () => act(() => app.connect(f.pair, how())) }, "Connect")),
    f.why && el("p", { className: "bad" }, f.why));
}

const userBox = (id) =>
  el("label", null,
    el("input", { key: `user${id}`, type: "checkbox", checked: userMode.has(id), onchange: (e) => (e.target.checked ? userMode.add(id) : userMode.delete(id)) }),
    "Keep Push in User Mode");

// Screens and controls that we cannot put together.
function partsCard() {
  const { screens: s, controls: c } = now;
  if (s.length === 0 && c.length === 0) return null;
  const list = (kind, title, all, none) => {
    if (!all.some((p) => p.id === picked[kind])) picked[kind] = null;
    return el("div", null,
      el("h3", null, title),
      el("ul", null, all.map((p) =>
        el("li", { className: picked[kind] === p.id ? "on" : "" },
          el("label", { className: "grow" },
            el("input", { key: kind + p.id, type: "radio", name: kind, checked: picked[kind] === p.id, disabled: p.unclear, onchange: () => { picked[kind] = p.id; redraw(); } }),
            el("span", null, p.name, el("p", { className: "dim" }, p.id))),
          !p.unclear && el("button", { key: `id${p.id}`, onclick: () => act(() => app.identify({ [kind]: p.id })) }, "Identify")))),
      all.length === 0 && el("p", { className: "dim" }, none));
  };
  // the MIDI name of both is hidden if one is connected
  const twins = c.some((p) => p.unclear) || s.some((p) => now.pushes.some((o) => o.name === p.name));
  const ready = picked.screen && picked.controls;
  return el("section", { className: "card", "aria-label": "Not clear" },
    twins
      ? el("p", null, "Two Pushes of one model have the same MIDI name, so the app cannot say which is which. Unplug one of them.")
      : s.length === 0 || c.length === 0
        ? el("p", null, "Only a part of a Push is there. Wait a moment. If it stays so, unplug the Push and plug it in again.")
        : el("p", null, "Choose the screen and the controls of the same Push. Identify makes them flash."),
    el("div", { className: "columns" },
      list("screen", "Screens", s, "None"),
      list("controls", "Pads and buttons", c, "None")),
    !twins && el("div", { className: "row" },
      userBox("parts"),
      el("button", { key: "parts", className: "main", disabled: !ready, onclick: () => act(() => app.connect({ screen: picked.screen, controls: picked.controls }, { user_mode: userMode.has("parts"), sockets: {} })) }, "Connect")));
}

// ---- Add-ons come and go ----

let asked = Promise.resolve();
const ask = (text, yes) => (asked = asked.then(() => askOne(text, yes)));

function askOne(text, yes) {
  const box = $("ask");
  box.querySelector("p").textContent = text;
  box.querySelector(".yes").textContent = yes;
  box.returnValue = "";
  box.showModal();
  return new Promise((then) =>
    box.addEventListener("close", () => then(box.returnValue === "yes"), { once: true }));
}
$("ask").querySelector(".yes").addEventListener("click", () => $("ask").close("yes"));
$("ask").querySelector(".no").addEventListener("click", () => $("ask").close(""));

// What came of it. `replace`: does it again, in place of the old one.
async function installed(outcome, replace) {
  if (!outcome) return;
  if (outcome.there) {
    const { id } = outcome.there;
    const yes = await ask(`${id} is installed already. Replace it? The files that you made in it stay.`, "Replace");
    return yes ? installed(await replace()) : undefined;
  }
  const { name, version: v, notes } = outcome.installed;
  say([`${name} ${version(v)} is installed.`, ...notes].join(" "));
  if ($("shop").open) await readShelf();
}

async function install(id, name, replace) {
  say(`Getting ${name}...`);
  await act(async () => installed(await app.install(id, replace), () => app.install(id, true)));
}

async function uninstall(a) {
  if (await ask(`Uninstall ${a.name}? It goes into the folder old-add-ons, nothing is deleted.`, "Uninstall")) {
    await act(() => app.uninstall(a.id), `${a.name} is no longer installed`);
    if ($("shop").open) await readShelf();
  }
}

const fromDisk = (folder) =>
  act(async () => installed(await app.chooseAndInstall(folder), app.installAgain));
$("from-folder").addEventListener("click", () => fromDisk(true));
$("from-file").addEventListener("click", () => fromDisk(false));

let shelf = null;

async function readShelf() {
  try {
    shelf = await app.shop();
  } catch (why) {
    shelf = { addons: [], notes: [String(why)] };
  }
  drawShelf();
}

function drawShelf() {
  if (!$("shop").open) return;
  if (!shelf) {
    $("shelf").replaceChildren(el("p", { className: "dim" }, "Asking GitHub..."));
    return;
  }
  const top = $("shelf").scrollTop;
  $("shelf").replaceChildren(
    ...shelf.notes.map((n) => el("p", { className: "dim" }, n)),
    ...shelf.addons.map(shelfCard));
  $("shelf").scrollTop = top;
}

function shelfCard(a) {
  const runs = now.pushes.some((p) => p.addon === a.id);
  const button = a.installed === null
    ? el("button", { className: "main", disabled: now.changing || !a.version, onclick: () => install(a.id, a.name, false) }, "Install")
    : a.newer
      ? el("button", { className: "new", disabled: now.changing || runs, title: runs ? "Stop it first" : "", onclick: () => install(a.id, a.name, true) }, "Update")
      : el("span", { className: "dim" }, "Installed");
  const page = a.homepage.startsWith("https://github.com/");
  return el("section", { className: "card", "aria-label": a.name },
    el("h3", null, a.name),
    el("p", { className: "dim" }, [a.author && `by ${a.author}`, a.version ? version(a.version) : "no version", a.installed !== null && `you have ${version(a.installed)}`].filter(Boolean).join(", ")),
    el("p", null, a.description),
    a.needs && el("p", null, `Needs ${a.needs}`),
    el("div", { className: "row" },
      page && el("button", { onclick: () => act(() => app.openPage(a.homepage)) }, "Page"),
      button));
}

$("open-shop").addEventListener("click", () => {
  $("shop").showModal();
  drawShelf();
  readShelf();
});

// ---- Settings and log ----

$("open-settings").addEventListener("click", () => $("settings").showModal());
$("check").addEventListener("change", (e) => act(() => app.setCheck(e.target.checked)));
$("new-app").querySelector(".get").addEventListener("click", () => act(() => app.openPage(now.new_app.address)));
$("new-app").querySelector(".later").addEventListener("click", () => {
  dismissed = true;
  $("new-app").hidden = true;
});

$("open-licenses").addEventListener("click", () => {
  $("licenses").showModal();
  act(async () => {
    $("texts").textContent ||= await app.licenses();
  });
});

// At the bottom of the window and of the settings. Both addresses: `may_open` in outside.rs.
const link = (text, address) =>
  el("button", { className: "link", title: address, onclick: () => act(() => app.openPage(address)) }, text);
for (const place of document.querySelectorAll(".about")) {
  place.append(
    el("span", null, "This project is not approved, endorsed or supported by Ableton."),
    el("nav", null,
      link("GitHub", "https://github.com/federico-pepe/push-forward-tethered"),
      link("Help on Discord", "https://discord.gg/8y6aYxy9nU")));
}

let seen = 0;
async function readLog() {
  const lines = await app.log(seen);
  if (lines.length === 0) return;
  const box = $("lines");
  const end = box.scrollHeight - box.scrollTop - box.clientHeight < 20;
  seen = lines.at(-1).number;
  box.append(...lines.map((l) => `${new Date(l.at).toLocaleTimeString()}  ${l.text}\n`));
  while (box.childNodes.length > 500) box.firstChild.remove();
  if (end) box.scrollTop = box.scrollHeight;
}
$("open-log").addEventListener("click", () => {
  $("log").showModal();
  act(readLog);
});

for (const button of document.querySelectorAll("dialog .close")) {
  button.addEventListener("click", () => button.closest("dialog").close());
}
// no menu of a browser: "Reload" and "Back" mean nothing here
addEventListener("contextmenu", (e) => e.preventDefault());

app.onNews(refresh);
refresh();
act(async () => {
  const about = await app.about();
  $("version").textContent = `PushForward Tethered ${about.version}`;
  $("log-file").textContent = `All of it is in ${about.log}`;
});
