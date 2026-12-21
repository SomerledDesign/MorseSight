import { convertFileSrc, invoke } from "@tauri-apps/api/core";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { open } from "@tauri-apps/plugin-dialog";
import { isProsign, spokenFor } from "./morse";
import { mergePracticeView, practiceView } from "./pgn";
import { DockableBox } from "./toolbox";
import type {
  Bootstrap,
  HelpCue,
  LessonParse,
  LoadedTutorial,
  MediaScan,
  ResolvedClip,
  Settings,
  SpeedPack,
  Token,
  TutorialInfo,
} from "./types";

const appEl = document.querySelector<HTMLDivElement>("#app")!;
const rackEl = document.querySelector<HTMLDivElement>("#rack")!;
const rackCountEl = document.querySelector<HTMLSpanElement>("#rack-count")!;
const telemetryEl = document.querySelector<HTMLDivElement>("#telemetry")!;
const speedSelect = document.querySelector<HTMLSelectElement>("#speed-select")!;
const modeToggle = document.querySelector<HTMLButtonElement>("#mode-toggle")!;
const mediaBtn = document.querySelector<HTMLButtonElement>("#media-btn")!;
const mediaStatus = document.querySelector<HTMLSpanElement>("#media-status")!;
const clipEl = document.querySelector<HTMLVideoElement>("#clip")!;
const idleEl = document.querySelector<HTMLDivElement>("#stage-idle")!;
const missEl = document.querySelector<HTMLDivElement>("#stage-miss")!;
const meterEl = document.querySelector<HTMLDivElement>("#meter")!;
const nowSound = document.querySelector<HTMLSpanElement>("#now-sound")!;
const nowClip = document.querySelector<HTMLSpanElement>("#now-clip")!;
const nowQueue = document.querySelector<HTMLSpanElement>("#now-queue")!;
const queueInput = document.querySelector<HTMLTextAreaElement>("#queue-input")!;
const queueClean = document.querySelector<HTMLTextAreaElement>("#queue-clean")!;
const sourceToggle = document.querySelector<HTMLButtonElement>("#source-toggle")!;
const queueView = document.querySelector<HTMLDivElement>("#queue-view")!;
const skipNote = document.querySelector<HTMLSpanElement>("#skip-note")!;
const highlightToggle = document.querySelector<HTMLInputElement>("#highlight-toggle")!;
const gapSlider = document.querySelector<HTMLInputElement>("#gap-slider")!;
const gapReadout = document.querySelector<HTMLSpanElement>("#gap-readout")!;
const groupCountEl = document.querySelector<HTMLInputElement>("#group-count")!;
const groupSizeEl = document.querySelector<HTMLInputElement>("#group-size")!;
const playBtn = document.querySelector<HTMLButtonElement>("#play-btn")!;
const replayBtn = document.querySelector<HTMLButtonElement>("#replay-btn")!;
const stopBtn = document.querySelector<HTMLButtonElement>("#stop-btn")!;
const generateBtn = document.querySelector<HTMLButtonElement>("#generate")!;
const loadTxtBtn = document.querySelector<HTMLButtonElement>("#load-txt")!;
const rackAllBtn = document.querySelector<HTMLButtonElement>("#rack-all")!;
const rackNoneBtn = document.querySelector<HTMLButtonElement>("#rack-none")!;
const helpTextEl = document.querySelector<HTMLSpanElement>("#help-text")!;
const trainingListEl = document.querySelector<HTMLDivElement>("#training-list")!;
const trainingBoxEl = document.querySelector<HTMLElement>("#training-box")!;
const trainingDockEl = document.querySelector<HTMLElement>("#training-dock")!;
const trainingGripEl = document.querySelector<HTMLElement>("#training-grip")!;
const trainingToggleEl = document.querySelector<HTMLButtonElement>("#training-dock-toggle")!;

let settings: Settings;
let scan: MediaScan;
let baseSymbols: string[] = [];
let tokens: Token[] = [];
let currentIndex = 0;
let playing = false;
let paused = false;
let focusMode = false;
let runId = 0;
let persistTimer = 0;
let meterTimer = 0;
let audioCtx: AudioContext | null = null;
let analyser: AnalyserNode | null = null;
let mediaSource: MediaElementAudioSourceNode | null = null;
let tutorials: TutorialInfo[] = [];
let helpCues: HelpCue[] = [];
let activeTutorialPath: string | null = null;
let sourceView = false;


/** Replace the full lesson source (tags included) and refresh both queue views. */
function setSourceText(text: string) {
  queueInput.value = text;
  queueClean.value = practiceView(text);
}

function renderSourceToggle() {
  sourceToggle.setAttribute("aria-pressed", String(sourceView));
  sourceToggle.classList.toggle("on", sourceView);
  sourceToggle.title = sourceView
    ? "Back to the clean practice text"
    : "Show the raw lesson file with its tags";
  queueInput.classList.toggle("hidden", !sourceView);
  queueClean.classList.toggle("hidden", sourceView);
}

function looksLikeLessonSource(text: string): boolean {
  return text
    .split(/\r?\n/)
    .some((line) => line.trim().startsWith("[") || line.trim().startsWith("#"));
}

function currentPack(): SpeedPack | undefined {
  return scan.speeds.find((pack) => pack.id === settings.speed) ?? scan.speeds[0];
}

function availableSymbols(): Set<string> {
  const pack = currentPack();
  if (!pack) return new Set();
  if (settings.lukaFlash && pack.flashAvailable) {
    return new Set([...pack.flashSymbols, ...pack.cwSymbols]);
  }
  return new Set(pack.cwSymbols);
}

function setStatus(message: string) {
  mediaStatus.textContent = message;
}

function setHelp(message: string) {
  helpTextEl.textContent = message;
}

function helpForIndex(index: number): string {
  let current = "Load a Koch lesson or add [Help = \"...\"] to a practice file.";
  for (const cue of helpCues) {
    if (cue.atToken <= index) current = cue.text;
  }
  return current;
}

function renderHelp(index = currentIndex) {
  setHelp(helpForIndex(index));
}

function renderTutorials() {
  trainingListEl.innerHTML = "";
  for (const lesson of tutorials) {
    const button = document.createElement("button");
    button.type = "button";
    button.className = "lesson";
    if (lesson.path === activeTutorialPath) button.classList.add("active");
    const num = document.createElement("span");
    num.className = "num";
    num.textContent = lesson.lesson ? String(lesson.lesson).padStart(2, "0") : "·";
    const title = document.createElement("span");
    title.textContent = lesson.title;
    const chars = document.createElement("span");
    chars.className = "chars";
    const newest = lesson.lesson === 1 ? lesson.chars.join(" ") : lesson.chars[lesson.chars.length - 1];
    chars.textContent = newest ?? "";
    chars.title = lesson.chars.join(" ");
    button.append(num, title, chars);
    button.addEventListener("click", () => void loadTutorial(lesson.path));
    trainingListEl.append(button);
  }
}

function schedulePersist() {
  window.clearTimeout(persistTimer);
  persistTimer = window.setTimeout(() => {
    void persistSettings();
  }, 180);
}

async function persistSettings() {
  settings.queueText = queueInput.value;
  settings.gapMs = Number(gapSlider.value);
  settings.highlight = highlightToggle.checked;
  settings.groupCount = Number(groupCountEl.value);
  settings.groupSize = Number(groupSizeEl.value);
  settings = await invoke<Settings>("save_operator_settings", { settings });
}

function renderTelemetry() {
  const pack = currentPack();
  const wpm = pack?.wpm ?? 20;
  const mode = settings.lukaFlash && pack?.flashAvailable ? "LUKA FLASH" : "CW ONLY";
  telemetryEl.textContent = `${wpm} WPM · 700 Hz · ${mode}`;
  modeToggle.textContent = mode;
  modeToggle.classList.toggle("on", Boolean(settings.lukaFlash && pack?.flashAvailable));
  modeToggle.disabled = !pack?.flashAvailable;
}

function renderMediaStatus() {
  const pack = currentPack();
  const source = scan.usingDemo ? "DEMO PACK" : scan.usingBundled ? "BUNDLED PACK" : scan.mediaRoot;
  const flash = pack?.flashAvailable ? `${pack.flashSymbols.length} FLASH` : "NO FLASH";
  const count = pack ? `${pack.cwSymbols.length} CW` : "NO CLIPS";
  mediaStatus.textContent = `${source} · ${settings.speed.toUpperCase()} · ${count} · ${flash}`;
}

function renderSpeeds() {
  speedSelect.innerHTML = "";
  for (const pack of scan.speeds) {
    const option = document.createElement("option");
    option.value = pack.id;
    option.textContent = pack.id.toUpperCase();
    speedSelect.append(option);
  }
  if (!scan.speeds.some((pack) => pack.id === settings.speed) && scan.speeds[0]) {
    settings.speed = scan.speeds[0].id;
  }
  speedSelect.value = settings.speed;
}

function renderRack() {
  const available = availableSymbols();
  rackEl.innerHTML = "";
  for (const symbol of baseSymbols) {
    const key = document.createElement("button");
    key.type = "button";
    key.className = "key";
    key.dataset.symbol = symbol;
    if (settings.active.includes(symbol)) key.classList.add("known");
    if (settings.trouble.includes(symbol)) key.classList.add("hard");
    if (!available.has(symbol)) key.classList.add("missing");
    if (tokens[currentIndex]?.symbol === symbol && (playing || paused)) {
      key.classList.add("playing");
    }
    const glyph = document.createElement("span");
    glyph.className = isProsign(symbol) ? "glyph prosign" : "glyph";
    glyph.textContent = symbol;
    const sound = document.createElement("span");
    sound.className = "sound";
    sound.textContent = spokenFor(symbol);
    key.append(glyph, sound);
    key.addEventListener("click", (event) => {
      if (event.shiftKey) {
        toggleActive(symbol);
        return;
      }
      void audition(symbol);
    });
    key.addEventListener("contextmenu", (event) => {
      event.preventDefault();
      toggleTrouble(symbol);
    });
    rackEl.append(key);
  }
  const known = settings.active.length;
  const hard = settings.trouble.length;
  rackCountEl.textContent = `${known} ARMED · ${hard} HARD`;
}

function toggleActive(symbol: string) {
  if (settings.active.includes(symbol)) {
    settings.active = settings.active.filter((item) => item !== symbol);
    settings.trouble = settings.trouble.filter((item) => item !== symbol);
  } else {
    settings.active = [...settings.active, symbol];
  }
  renderRack();
  schedulePersist();
}

function toggleTrouble(symbol: string) {
  if (!settings.active.includes(symbol)) {
    settings.active = [...settings.active, symbol];
  }
  if (settings.trouble.includes(symbol)) {
    settings.trouble = settings.trouble.filter((item) => item !== symbol);
  } else {
    settings.trouble = [...settings.trouble, symbol];
  }
  renderRack();
  schedulePersist();
}

function renderQueueView() {
  queueView.innerHTML = "";
  tokens.forEach((token, index) => {
    const span = document.createElement("span");
    span.className = "tok";
    if (token.kind === "space") {
      span.classList.add("space");
      span.textContent = " ";
    } else {
      span.textContent = token.display;
      if (isProsign(token.symbol)) span.classList.add("prosign");
    }
    if (settings.highlight && index === currentIndex && (playing || paused)) {
      span.classList.add("current");
    }
    queueView.append(span);
  });
  renderHelp(currentIndex);
  const total = tokens.filter((token) => token.kind === "char").length;
  const seen = tokens.slice(0, currentIndex).filter((token) => token.kind === "char").length;
  const currentChar = tokens[currentIndex]?.kind === "char" && (playing || paused) ? 1 : 0;
  nowQueue.textContent = `${Math.min(seen + currentChar, total)} / ${total}`;
}

async function refreshTokens() {
  const result = await invoke<LessonParse>("parse_lesson_text", { text: queueInput.value });
  tokens = result.tokens;
  helpCues = result.helpCues;
  skipNote.textContent = result.skipped.length ? `SKIP ${result.skipped.join(" ")}` : "";
  if (currentIndex >= tokens.length) currentIndex = 0;
  renderQueueView();
  renderHelp(currentIndex);
}

function showIdle() {
  clipEl.classList.remove("visible");
  clipEl.removeAttribute("src");
  idleEl.classList.remove("hidden");
  missEl.classList.add("hidden");
}

function showMissing(message: string) {
  clipEl.classList.remove("visible");
  idleEl.classList.add("hidden");
  missEl.classList.remove("hidden");
  missEl.textContent = message;
}

function showClip() {
  idleEl.classList.add("hidden");
  missEl.classList.add("hidden");
  clipEl.classList.add("visible");
}

function updateNow(symbol: string | null, clipLabel: string) {
  nowSound.textContent = symbol ? spokenFor(symbol) : "";
  nowClip.textContent = clipLabel;
  renderRack();
  renderQueueView();
}

function buildMeter() {
  meterEl.innerHTML = "";
  for (let i = 0; i < 40; i += 1) {
    meterEl.append(document.createElement("span"));
  }
}

function paintMeter(level: number) {
  const bars = [...meterEl.children] as HTMLSpanElement[];
  const lit = Math.round(Math.max(0, Math.min(1, level)) * bars.length);
  bars.forEach((bar, index) => {
    bar.classList.toggle("lit", index < lit);
    bar.classList.toggle("peak", index === lit - 1 && lit > 0);
  });
}

function ensureAnalyser() {
  if (analyser || mediaSource) return;
  try {
    audioCtx = new AudioContext();
    mediaSource = audioCtx.createMediaElementSource(clipEl);
    analyser = audioCtx.createAnalyser();
    analyser.fftSize = 256;
    mediaSource.connect(analyser);
    analyser.connect(audioCtx.destination);
  } catch {
    analyser = null;
  }
}

function startMeter() {
  stopMeter();
  const data = analyser ? new Uint8Array(analyser.frequencyBinCount) : null;
  const tick = () => {
    if (analyser && data && !clipEl.paused) {
      analyser.getByteFrequencyData(data);
      const avg = data.reduce((sum, value) => sum + value, 0) / data.length;
      paintMeter(avg / 180);
    } else if (!clipEl.paused && clipEl.duration) {
      const pulse = 0.35 + 0.45 * Math.abs(Math.sin(clipEl.currentTime * 18));
      paintMeter(pulse);
    } else {
      paintMeter(0.04);
    }
    meterTimer = window.requestAnimationFrame(tick);
  };
  meterTimer = window.requestAnimationFrame(tick);
}

function stopMeter() {
  if (meterTimer) window.cancelAnimationFrame(meterTimer);
  meterTimer = 0;
  paintMeter(0);
}

function wait(ms: number, id: number): Promise<void> {
  return new Promise((resolve) => {
    const started = performance.now();
    const step = () => {
      if (id !== runId || !playing) {
        resolve();
        return;
      }
      if (performance.now() - started >= ms) {
        resolve();
        return;
      }
      window.setTimeout(step, 16);
    };
    step();
  });
}

function waitForClipEnd(id: number): Promise<void> {
  return new Promise((resolve) => {
    const onEnded = () => {
      cleanup();
      resolve();
    };
    const onWatch = () => {
      if (id !== runId || !playing) {
        cleanup();
        resolve();
      }
    };
    const timer = window.setInterval(onWatch, 40);
    const cleanup = () => {
      clipEl.removeEventListener("ended", onEnded);
      window.clearInterval(timer);
    };
    clipEl.addEventListener("ended", onEnded);
  });
}

async function playClip(symbol: string, id: number): Promise<void> {
  const clip = await invoke<ResolvedClip>("resolve_clip_path", {
    symbol,
    speed: settings.speed,
    flash: settings.lukaFlash,
  });
  if (id !== runId) return;
  if (!clip.exists) {
    updateNow(symbol, "MISSING");
    showMissing(`NO CLIP · ${clip.filename}`);
    await wait(700, id);
    return;
  }

  const mode = clip.flashUsed ? "LUKA FLASH" : clip.fallback ? "CW FALLBACK" : "CW ONLY";
  updateNow(symbol, `${clip.filename} · ${mode}`);
  showClip();
  clipEl.src = convertFileSrc(clip.path);
  try {
    ensureAnalyser();
    if (audioCtx?.state === "suspended") await audioCtx.resume();
    await clipEl.play();
  } catch (error) {
    showMissing(`PLAYBACK ERROR · ${String(error)}`);
    await wait(700, id);
    return;
  }
  await waitForClipEnd(id);
}

async function runQueue(fromIndex: number) {
  const id = ++runId;
  playing = true;
  paused = false;
  playBtn.textContent = "SPACE PAUSE";
  startMeter();
  currentIndex = fromIndex;

  while (playing && id === runId && currentIndex < tokens.length) {
    const token = tokens[currentIndex];
    renderHelp(currentIndex);
    if (token.kind === "space") {
      updateNow(null, "WORD GAP");
      await wait(Math.max(settings.gapMs * 3, 180), id);
    } else {
      await playClip(token.symbol, id);
      if (!playing || id !== runId) break;
      await wait(settings.gapMs, id);
    }
    if (!playing || id !== runId) break;
    currentIndex += 1;
    renderHelp(currentIndex);
  }

  if (id === runId) {
    playing = false;
    paused = false;
    playBtn.textContent = "SPACE PLAY";
    stopMeter();
    if (currentIndex >= tokens.length) {
      const finishedAt = tokens.length;
      currentIndex = 0;
      updateNow(null, "COMPLETE");
      showIdle();
      renderHelp(finishedAt);
    } else {
      renderQueueView();
      renderHelp(currentIndex);
    }
    renderRack();
  }
}

async function togglePlay() {
  if (playing) {
    playing = false;
    paused = true;
    runId += 1;
    clipEl.pause();
    playBtn.textContent = "SPACE PLAY";
    stopMeter();
    renderQueueView();
    return;
  }
  await refreshTokens();
  if (!tokens.length) {
    setStatus("QUEUE EMPTY");
    return;
  }
  const startAt = paused ? currentIndex : 0;
  await runQueue(startAt);
}

async function replayCurrent() {
  await refreshTokens();
  if (!tokens.length) return;
  const token = tokens[Math.min(currentIndex, tokens.length - 1)];
  playing = false;
  runId += 1;
  clipEl.pause();
  if (!token || token.kind === "space") {
    updateNow(null, "WORD GAP");
    return;
  }
  const id = ++runId;
  playing = true;
  paused = false;
  startMeter();
  await playClip(token.symbol, id);
  if (id === runId) {
    playing = false;
    paused = true;
    stopMeter();
    playBtn.textContent = "SPACE PLAY";
  }
}

async function audition(symbol: string) {
  playing = false;
  paused = false;
  runId += 1;
  clipEl.pause();
  const id = ++runId;
  playing = true;
  startMeter();
  await playClip(symbol, id);
  if (id === runId) {
    playing = false;
    stopMeter();
    playBtn.textContent = "SPACE PLAY";
    renderQueueView();
  }
}

function stopPlayback() {
  playing = false;
  paused = false;
  runId += 1;
  clipEl.pause();
  currentIndex = 0;
  playBtn.textContent = "SPACE PLAY";
  stopMeter();
  showIdle();
  updateNow(null, "STANDBY");
}

async function applyScan(next: MediaScan) {
  scan = next;
  renderSpeeds();
  renderTelemetry();
  renderMediaStatus();
  renderRack();
}

async function chooseMediaRoot() {
  const selected = await open({
    directory: true,
    multiple: false,
    title: "Choose MorseSight media root",
  });
  if (!selected || Array.isArray(selected)) return;
  const next = await invoke<MediaScan>("set_media_root", { path: selected });
  settings.mediaRoot = selected;
  await applyScan(next);
  await refreshTutorials();
}

async function applyLessonParse(parse: LessonParse, armChars: boolean) {
  if (armChars && parse.chars.length) {
    settings.active = [...parse.chars];
    settings.trouble = settings.trouble.filter((symbol) => settings.active.includes(symbol));
  }
  if (parse.mode === "flash") settings.lukaFlash = true;
  if (parse.mode === "cw") settings.lukaFlash = false;
  if (parse.gapMs !== null) {
    settings.gapMs = parse.gapMs;
    gapSlider.value = String(parse.gapMs);
    gapReadout.textContent = `${parse.gapMs} ms`;
  }
  renderTelemetry();
  renderRack();
}

async function loadTextPath(path: string) {
  const text = await invoke<string>("read_text_file", { path });
  setSourceText(text);
  currentIndex = 0;
  activeTutorialPath = path;
  const parse = await invoke<LessonParse>("parse_lesson_text", { text });
  await applyLessonParse(parse, parse.chars.length > 0);
  await refreshTokens();
  renderTutorials();
  schedulePersist();
}

async function loadTutorial(path: string) {
  const loaded = await invoke<LoadedTutorial>("load_tutorial", { path });
  setSourceText(loaded.text);
  currentIndex = 0;
  activeTutorialPath = loaded.info.path;
  await applyLessonParse(loaded.parse, true);
  await refreshTokens();
  renderTutorials();
  schedulePersist();
}

async function refreshTutorials() {
  tutorials = await invoke<TutorialInfo[]>("list_training_files");
  renderTutorials();
}

async function loadTextFile() {
  const selected = await open({
    multiple: false,
    title: "Load practice text",
    filters: [{ name: "Text", extensions: ["txt", "text"] }],
  });
  if (!selected || Array.isArray(selected)) return;
  await loadTextPath(selected);
}

async function generateGroup() {
  try {
    const text = await invoke<string>("generate_group", {
      active: settings.active,
      trouble: settings.trouble,
      groupCount: Number(groupCountEl.value),
      groupSize: Number(groupSizeEl.value),
    });
    setSourceText(text);
    currentIndex = 0;
    await refreshTokens();
    schedulePersist();
  } catch (error) {
    setStatus(String(error));
  }
}

function toggleFocus() {
  focusMode = !focusMode;
  appEl.classList.toggle("focus", focusMode);
}

function isTypingTarget(target: EventTarget | null): boolean {
  return target instanceof HTMLTextAreaElement || target instanceof HTMLInputElement;
}

async function boot() {
  buildMeter();
  const boot = await invoke<Bootstrap>("bootstrap");
  settings = boot.settings;
  scan = boot.scan;
  baseSymbols = boot.baseSymbols;
  tutorials = boot.tutorials;
  new DockableBox({
    box: trainingBoxEl,
    dock: trainingDockEl,
    handle: trainingGripEl,
    toggle: trainingToggleEl,
    storageKey: "morsesight.trainingBox",
  });
  renderTutorials();
  setSourceText(settings.queueText);
  renderSourceToggle();
  gapSlider.value = String(settings.gapMs);
  gapReadout.textContent = `${settings.gapMs} ms`;
  highlightToggle.checked = settings.highlight;
  groupCountEl.value = String(settings.groupCount);
  groupSizeEl.value = String(settings.groupSize);
  await applyScan(scan);
  await refreshTokens();
  showIdle();
  updateNow(null, "STANDBY");

  playBtn.addEventListener("click", () => void togglePlay());
  replayBtn.addEventListener("click", () => void replayCurrent());
  stopBtn.addEventListener("click", stopPlayback);
  generateBtn.addEventListener("click", () => void generateGroup());
  loadTxtBtn.addEventListener("click", () => void loadTextFile());
  mediaBtn.addEventListener("click", () => void chooseMediaRoot());
  rackAllBtn.addEventListener("click", () => {
    settings.active = [...baseSymbols];
    renderRack();
    schedulePersist();
  });
  rackNoneBtn.addEventListener("click", () => {
    settings.active = [];
    settings.trouble = [];
    renderRack();
    schedulePersist();
  });
  modeToggle.addEventListener("click", () => {
    settings.lukaFlash = !settings.lukaFlash;
    renderTelemetry();
    renderRack();
    schedulePersist();
  });
  speedSelect.addEventListener("change", () => {
    settings.speed = speedSelect.value;
    renderTelemetry();
    renderMediaStatus();
    renderRack();
    schedulePersist();
  });
  gapSlider.addEventListener("input", () => {
    settings.gapMs = Number(gapSlider.value);
    gapReadout.textContent = `${settings.gapMs} ms`;
    schedulePersist();
  });
  highlightToggle.addEventListener("change", () => {
    settings.highlight = highlightToggle.checked;
    renderQueueView();
    schedulePersist();
  });
  groupCountEl.addEventListener("change", schedulePersist);
  groupSizeEl.addEventListener("change", schedulePersist);
  queueInput.addEventListener("input", () => {
    currentIndex = 0;
    queueClean.value = practiceView(queueInput.value);
    void refreshTokens();
    schedulePersist();
  });

  queueClean.addEventListener("input", () => {
    currentIndex = 0;
    if (looksLikeLessonSource(queueClean.value)) {
      // Pasted or typed lesson source: keep its tags, but stay in the clean view.
      queueInput.value = queueClean.value;
      queueClean.value = practiceView(queueInput.value);
    } else {
      queueInput.value = mergePracticeView(queueInput.value, queueClean.value);
    }
    void refreshTokens();
    schedulePersist();
  });

  sourceToggle.addEventListener("click", () => {
    sourceView = !sourceView;
    if (!sourceView) queueClean.value = practiceView(queueInput.value);
    renderSourceToggle();
  });

  window.addEventListener("keydown", (event) => {
    if (event.key === "Tab") {
      event.preventDefault();
      toggleFocus();
      return;
    }
    if (isTypingTarget(event.target) && event.key !== "Escape") {
      return;
    }
    if (event.code === "Space") {
      event.preventDefault();
      void togglePlay();
    } else if (event.key === "r" || event.key === "R") {
      event.preventDefault();
      void replayCurrent();
    } else if (event.key === "l" || event.key === "L") {
      event.preventDefault();
      if (!modeToggle.disabled) modeToggle.click();
    }
  });

  window.addEventListener("paste", (event) => {
    if (isTypingTarget(event.target)) return;
    const text = event.clipboardData?.getData("text");
    if (!text) return;
    event.preventDefault();
    setSourceText(text);
    currentIndex = 0;
    void refreshTokens();
    schedulePersist();
  });

  const windowHandle = getCurrentWindow();
  await windowHandle.onDragDropEvent(async (event) => {
    if (event.payload.type === "over") {
      appEl.classList.add("drop-target");
      return;
    }
    appEl.classList.remove("drop-target");
    if (event.payload.type !== "drop") return;
    const path = event.payload.paths[0];
    if (!path) return;
    try {
      if (path.toLowerCase().endsWith(".txt") || path.toLowerCase().endsWith(".text")) {
        await loadTextPath(path);
      } else {
        const next = await invoke<MediaScan>("set_media_root", { path });
        settings.mediaRoot = path;
        await applyScan(next);
        await refreshTutorials();
      }
    } catch (error) {
      setStatus(String(error));
    }
  });
}

void boot().catch((error) => {
  setStatus(`BOOT ERROR · ${String(error)}`);
  console.error(error);
});
