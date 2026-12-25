const $ = (id) => document.getElementById(id);
const COLORS = ["#cf372e", "#f0822c", "#f6c12f", "#52b04b", "#1ca9a3", "#1f6fd0", "#8450d4", "#e96baa"];
const LIGHT_TEXT = [0, 5, 6];
const BAR = 240 / BPM, LOOP = BAR * 4;

// The board. A few gaps are left open so there's something to add.
const on = { Drums: [1, 1, 1, 1], Bass: [1, 1, 1, 1], Chords: [1, 1, 1, 1], Arp: [0, 0, 1, 1], Strings: [0, 0, 0, 0], Hook: [1, 1, 0, 0] };
const state = LANES.map((l) => on[l.name].map(Boolean));
const bricks = LANES.map((lane, li) => {
  const row = document.createElement("div");
  row.className = "lane";
  row.style.setProperty("--c", COLORS[lane.color]);
  row.innerHTML = `<span>${lane.name}</span>`;
  const rows = lane.bars.flat().map((n) => n[2]);
  const low = Math.min(...rows), high = Math.max(...rows) + 1;
  const buttons = lane.bars.map((notes, bar) => {
    const b = document.createElement("button");
    b.type = "button";
    b.className = "brick";
    b.setAttribute("aria-label", `${lane.name}, bar ${bar + 1}`);
    b.innerHTML = `<svg viewBox="0 0 160 ${(high - low) * 10}" preserveAspectRatio="none" aria-hidden="true">` +
      notes.map(([x, w, y]) => `<rect x="${x * 10}" y="${(high - 1 - y) * 10}" width="${Math.min(w, 16 - x) * 10 - 2}" height="10"/>`).join("") + "</svg>";
    b.onclick = () => set(li, bar, !state[li][bar]);
    row.append(b);
    return b;
  });
  $("lanes").append(row);
  return buttons;
});
function set(li, bar, value) {
  state[li][bar] = value;
  bricks[li][bar].setAttribute("aria-pressed", value);
  if (live) {
    live.planned[li] = -1;
    if (Math.floor(beat() / BAR) % 4 === bar) live.gains[li].gain.setTargetAtTime(value ? 1 : 0, audio.currentTime, 0.008);
  }
}
const setAll = (value) => state.forEach((bars, li) => bars.forEach((_, bar) => set(li, bar, value)));

// The sound: six loops started together, each opened and closed bar by bar.
let audio, buffers, live = null, loading = false;
const beat = () => Math.max(0, audio.currentTime - live.t0);
state.forEach((bars, li) => bars.forEach((v, bar) => set(li, bar, v)));

async function load() {
  buffers ??= await Promise.all(LANES.map(async (l) => {
    const r = await fetch(`audio/${l.name.toLowerCase()}.mp3`);
    if (!r.ok) throw new Error(r.status);
    return audio.decodeAudioData(await r.arrayBuffer());
  }));
}
function start() {
  const master = audio.createGain();
  master.gain.value = 0.5;
  master.connect(audio.destination);
  live = { t0: audio.currentTime + 0.08, master, gains: [], sources: [], planned: LANES.map(() => -1) };
  buffers.forEach((buffer, li) => {
    // Browsers that don't trim the MP3 encoder's padding play everything slightly late.
    const from = LEAD + (buffer.duration - LOOP - LEAD * 2 > 0.02 ? 1105 / 44100 : 0);
    const gain = audio.createGain(), source = audio.createBufferSource();
    gain.gain.value = state[li][0] ? 1 : 0;
    Object.assign(source, { buffer, loop: true, loopStart: from, loopEnd: from + LOOP });
    source.connect(gain).connect(master);
    source.start(live.t0, from);
    live.gains.push(gain);
    live.sources.push(source);
  });
  live.timer = setInterval(plan, 50);
  requestAnimationFrame(draw);
}
function stop() {
  clearInterval(live.timer);
  live.master.gain.setTargetAtTime(0, audio.currentTime, 0.02);
  live.sources.forEach((s) => s.stop(audio.currentTime + 0.2));
  live = null;
}
/** Sets each lane's level for the bar that's about to begin. */
function plan() {
  // Hidden tabs only get a timer tick a second, so look further ahead there.
  const next = Math.floor(beat() / BAR) + 1, at = live.t0 + next * BAR;
  if (at - audio.currentTime > (document.hidden ? 1.6 : 0.2)) return;
  live.gains.forEach((g, li) => {
    if (live.planned[li] === next) return;
    live.planned[li] = next;
    g.gain.setTargetAtTime(state[li][next % 4] ? 1 : 0, Math.max(audio.currentTime, at - 0.012), 0.003);
  });
}
function draw() {
  if (!live) return;
  $("head").style.left = `${(beat() % LOOP) / LOOP * 100}%`;
  requestAnimationFrame(draw);
}
$("play").onclick = async () => {
  if (loading) return;
  if (live) {
    stop();
  } else {
    loading = true;
    $("play-text").textContent = "Loading";
    try {
      audio ??= new AudioContext();
      await audio.resume();
      await load();
      start();
      $("status").textContent = "Six parts of the demo song, played by Blockhaus itself.";
    } catch {
      $("status").textContent = "The song didn't load. Check your connection and press Play again.";
    }
    loading = false;
  }
  $("play-text").textContent = live ? "Stop" : "Play";
  document.querySelector(".board").classList.toggle("playing", !!live);
};
$("fill").onclick = () => setAll(true);
$("clear").onclick = () => setAll(false);

// The tour.
const VIEWS = [
  ["Start", "start", "Pick a style and you get a finished little song. Everything in it can be changed.", "The start screen, offering eight styles from House to Shuffle"],
  ["Beats", "beats", "Click squares to lay a beat, or drop in a ready-made one.", "The Beats view: a grid of red blocks with one row for each drum"],
  ["Notes", "notes", "Draw notes by hand, or drop in chords, a bass line or a melody that fits the song.", "The Notes view: a piano roll with purple notes"],
  ["Song", "song", "Stack patterns into a song. Pull a brick's edge to repeat it, or press Build it for me.", "The Song view: patterns laid out as coloured bricks on lanes"],
  ["Mixer", "mixer", "Set how loud each sound is, and give it echo, room or crunch.", "The Mixer view: a fader for every sound, with effects below"],
  ["Sound", "sound", "Choose a sound and shape it. The controls that matter most come first.", "The Sound view: a list of synths next to controls that look like stacks of bricks"],
];
const tabs = document.querySelector(".tabs");
VIEWS.forEach(([name], i) => {
  const b = document.createElement("button");
  b.type = "button";
  b.id = `tab-${i}`;
  b.textContent = name;
  b.setAttribute("role", "tab");
  b.setAttribute("aria-controls", "screen");
  b.onclick = () => show(i);
  tabs.append(b);
});
tabs.onkeydown = (e) => {
  const step = { ArrowRight: 1, ArrowLeft: -1 }[e.key];
  if (!step) return;
  const i = ([...tabs.children].indexOf(document.activeElement) + step + VIEWS.length) % VIEWS.length;
  show(i);
  tabs.children[i].focus();
};
function show(i) {
  const [, file, text, alt] = VIEWS[i];
  [...tabs.children].forEach((t, j) => {
    t.setAttribute("aria-selected", i === j);
    t.tabIndex = i === j ? 0 : -1;
  });
  $("screen").setAttribute("aria-labelledby", `tab-${i}`);
  $("caption").textContent = text;
  Object.assign($("shot"), { src: `img/${file}.png`, alt });
  $("shot-link").href = `img/${file}.png`;
}
show(0);

// The wall of sounds.
for (const [name, color, sounds] of SOUNDS) {
  const ul = document.createElement("ul");
  ul.className = "group";
  ul.setAttribute("aria-label", name);
  ul.style.setProperty("--c", COLORS[color]);
  ul.style.setProperty("--t", LIGHT_TEXT.includes(color) ? "#fff" : "#1d1f33");
  for (const s of sounds) ul.append(Object.assign(document.createElement("li"), { textContent: s }));
  $("wall").append(ul);
}

$("copy").onclick = async () => {
  try {
    await navigator.clipboard.writeText($("commands").textContent);
    $("copy").textContent = "Copied";
  } catch {
    getSelection().selectAllChildren($("commands"));
    $("copy").textContent = "Selected, press Ctrl+C";
  }
  setTimeout(() => ($("copy").textContent = "Copy"), 2000);
};
