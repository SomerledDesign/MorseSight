/**
 * Keyboard Warm-up Quiz and weighted Keyboard Test.
 *
 * Both play CW-only audio and keep the big screen free of the glyph while the
 * operator answers, so they copy by ear. Scoring lives in Rust (testing.rs).
 */
import { convertFileSrc, invoke } from "@tauri-apps/api/core";
import { isProsign, spokenFor } from "./morse";
import type { ProfileView, ResolvedClip, TutorialInfo } from "./types";

export interface TestItem {
  expected: string;
  answer: string | null;
  latencyMs: number;
}

interface CharStat {
  symbol: string;
  attempts: number;
  correct: number;
  misses: number;
}

interface Confusion {
  expected: string;
  answered: string;
  count: number;
}

export interface TestResult {
  weightedScorePct: number;
  rawAccuracyPct: number;
  passed: boolean;
  totalItems: number;
  correctItems: number;
  perChar: CharStat[];
  confusions: Confusion[];
  xpAwarded: number;
}

interface RecordedTest {
  result: TestResult;
  profile: ProfileView;
}

export interface DrillHost {
  clip: HTMLVideoElement;
  speed: () => string;
  tutorials: () => TutorialInfo[];
  profile: () => ProfileView | null;
  activeLesson: () => number | null;
  stopPractice: () => void;
  setProfile: (profile: ProfileView) => void;
  loadLesson: (lesson: number) => Promise<void>;
  localDate: () => string;
  setStatus: (message: string) => void;
}

type Mode = "warmup" | "test";
type Phase = "idle" | "offer" | "playing" | "awaiting" | "feedback" | "summary";

const TEST_LENGTH = 25;
const WARMUP_LENGTH = 10;
const TEST_TIMEOUT_MS = 10000;
const CHORD_MS = 1500;
const PROSIGN_KEYS: Record<string, string> = { F2: "BT", F3: "AS", F4: "HH", F5: "AR" };
const PROSIGN_KEY_LABEL: Record<string, string> = { BT: "F2", AS: "F3", HH: "F4", AR: "F5" };

const $ = <T extends HTMLElement>(selector: string) => document.querySelector<T>(selector)!;

export class Drill {
  private host: DrillHost;
  private mode: Mode = "test";
  private phase: Phase = "idle";
  private lesson = 1;
  private chars: string[] = [];
  private sequence: string[] = [];
  private index = 0;
  private items: TestItem[] = [];
  private promptEndedAt = 0;
  private timeoutTimer = 0;
  private chordTimer = 0;
  private chordPrefix = "";
  private pendingTestAfterWarmup = false;
  private sessionStartedAt = 0;
  private playToken = 0;
  private warmupCorrect = 0;

  private root = $("#drill");
  private title = $("#drill-title");
  private progress = $("#drill-progress");
  private prompt = $("#drill-prompt");
  private feedback = $("#drill-feedback");
  private answerEl = $("#drill-answer");
  private prosigns = $("#drill-prosigns");
  private hint = $("#drill-hint");
  private offer = $("#drill-offer");
  private summary = $("#drill-summary");
  private actions = this.root.querySelector<HTMLElement>(".drill-actions")!;
  private center = this.root.querySelector<HTMLElement>(".drill-center")!;

  constructor(host: DrillHost) {
    this.host = host;
    $("#warmup-btn").addEventListener("click", (event) => {
      event.stopPropagation();
      void this.request("warmup");
    });
    $("#test-btn").addEventListener("click", (event) => {
      event.stopPropagation();
      void this.request("test");
    });
    $("#drill-exit").addEventListener("click", () => void this.exit());
    $("#drill-replay").addEventListener("click", () => void this.replay());
    $("#drill-skip").addEventListener("click", () => this.skip());
    $("#offer-warmup").addEventListener("click", () => {
      this.pendingTestAfterWarmup = true;
      void this.begin("warmup");
    });
    $("#offer-skip").addEventListener("click", () => {
      void this.markWarmupDone().then(() => this.begin("test"));
    });
    $("#offer-cancel").addEventListener("click", () => void this.exit());
    window.addEventListener("keydown", (event) => this.onKey(event), true);
  }

  isActive(): boolean {
    return this.phase !== "idle";
  }

  /** Lesson to drill: the loaded Koch lesson, else the operator's current lesson. */
  targetLesson(): number {
    return this.host.activeLesson() ?? this.host.profile()?.currentLesson ?? 1;
  }

  lessonUnlocked(lesson: number): boolean {
    const profile = this.host.profile();
    if (!profile) return true;
    return profile.freePlay || lesson <= profile.unlockedThrough;
  }

  async request(mode: Mode, lesson = this.targetLesson()) {
    if (!this.lessonUnlocked(lesson)) {
      this.host.setStatus(`LESSON ${lesson} IS LOCKED`);
      return;
    }
    const tutorial = this.host.tutorials().find((item) => item.lesson === lesson);
    if (!tutorial || tutorial.chars.length === 0) {
      this.host.setStatus("NO LESSON CHARACTERS");
      return;
    }
    this.host.stopPractice();
    this.lesson = lesson;
    this.chars = [...tutorial.chars];
    this.sessionStartedAt = performance.now();
    this.root.classList.remove("hidden");
    const profile = this.host.profile();
    if (mode === "test" && profile && !profile.keyboardWarmupDone) {
      this.showOffer();
      return;
    }
    await this.begin(mode);
  }

  private showOffer() {
    this.phase = "offer";
    this.title.textContent = `KEYBOARD TEST, LESSON ${this.lesson}`;
    this.progress.textContent = "";
    this.center.classList.add("hidden");
    this.actions.classList.add("hidden");
    this.prosigns.classList.add("hidden");
    this.summary.classList.add("hidden");
    this.offer.classList.remove("hidden");
  }

  private newChars(): string[] {
    if (this.lesson <= 1) return [...this.chars];
    return [this.chars[this.chars.length - 1]];
  }

  private async begin(mode: Mode) {
    this.mode = mode;
    this.offer.classList.add("hidden");
    this.summary.classList.add("hidden");
    this.center.classList.remove("hidden");
    this.actions.classList.remove("hidden");
    this.index = 0;
    this.items = [];
    this.warmupCorrect = 0;
    const length = mode === "test" ? TEST_LENGTH : WARMUP_LENGTH;
    try {
      this.sequence = await invoke<string[]>("generate_test_sequence", {
        today: this.host.localDate(),
        chars: this.chars,
        newChars: this.newChars(),
        length,
        seed: Math.floor(Math.random() * 1e9),
      });
    } catch (error) {
      this.host.setStatus(String(error));
      void this.exit();
      return;
    }
    this.title.textContent =
      mode === "test" ? `KEYBOARD TEST, LESSON ${this.lesson}` : `KEY WARM UP, LESSON ${this.lesson}`;
    this.renderProsignButtons();
    this.hint.textContent =
      mode === "test"
        ? "Listen, then type. SKIP if you missed it."
        : "Untimed. Listen, then type. REPLAY plays it again.";
    await this.nextPrompt();
  }

  private lessonProsigns(): string[] {
    return this.chars.filter((symbol) => isProsign(symbol));
  }

  private renderProsignButtons() {
    const list = this.lessonProsigns();
    this.prosigns.innerHTML = "";
    if (!list.length) {
      this.prosigns.classList.add("hidden");
      return;
    }
    this.prosigns.classList.remove("hidden");
    const label = document.createElement("span");
    label.className = "dim";
    label.textContent = "PROSIGNS: type both letters, or";
    this.prosigns.append(label);
    for (const symbol of list) {
      const button = document.createElement("button");
      button.type = "button";
      button.className = "prosign-btn";
      const key = PROSIGN_KEY_LABEL[symbol];
      button.textContent = key ? `${symbol} (${key})` : symbol;
      button.addEventListener("click", () => this.submit(symbol));
      this.prosigns.append(button);
    }
  }

  private async nextPrompt() {
    if (this.index >= this.sequence.length) {
      await this.finish();
      return;
    }
    this.progress.textContent = `${this.index + 1} / ${this.sequence.length}`;
    this.feedback.textContent = "";
    this.feedback.className = "drill-feedback";
    this.answerEl.textContent = "";
    this.clearChord();
    await this.playPrompt();
  }

  private async playPrompt() {
    const symbol = this.sequence[this.index];
    const token = ++this.playToken;
    this.phase = "playing";
    this.prompt.textContent = "LISTEN";
    this.prompt.classList.add("listening");
    window.clearTimeout(this.timeoutTimer);
    try {
      const clip = await invoke<ResolvedClip>("resolve_clip_path", {
        symbol,
        speed: this.host.speed(),
        flash: false,
      });
      if (token !== this.playToken) return;
      if (!clip.exists) {
        this.prompt.textContent = `NO CLIP FOR ${symbol}`;
        return;
      }
      const video = this.host.clip;
      video.classList.remove("visible");
      video.src = convertFileSrc(clip.path);
      await new Promise<void>((resolve) => {
        const done = () => {
          video.removeEventListener("ended", done);
          video.removeEventListener("error", done);
          resolve();
        };
        video.addEventListener("ended", done);
        video.addEventListener("error", done);
        video.play().catch(() => done());
      });
    } catch {
      // fall through and still accept an answer
    }
    if (token !== this.playToken || (this.phase as Phase) !== "playing") return;
    this.phase = "awaiting";
    this.prompt.classList.remove("listening");
    this.prompt.textContent = "TYPE IT";
    this.promptEndedAt = performance.now();
    if (this.mode === "test") {
      this.timeoutTimer = window.setTimeout(() => this.submit(null), TEST_TIMEOUT_MS);
    }
  }

  private async replay() {
    if (this.phase !== "awaiting" && this.phase !== "feedback") return;
    if (this.phase === "feedback" && this.mode === "test") return;
    const wasFeedback = this.phase === "feedback";
    this.clearChord();
    await this.playPrompt();
    if (wasFeedback) {
      // Replaying after warm up feedback should not restart the answer.
      this.phase = "feedback";
      window.clearTimeout(this.timeoutTimer);
    }
  }

  private skip() {
    if (this.phase === "awaiting" || this.phase === "playing") this.submit(null);
  }

  private clearChord() {
    window.clearTimeout(this.chordTimer);
    this.chordTimer = 0;
    this.chordPrefix = "";
  }

  private onKey(event: KeyboardEvent) {
    if (!this.isActive()) return;
    if (event.key === "Escape") {
      event.preventDefault();
      event.stopPropagation();
      const app = document.querySelector<HTMLElement>("#app");
      if (app?.classList.contains("focus")) {
        // Leave Focus View first; keep the warm up or test running.
        app.classList.remove("focus");
        window.dispatchEvent(new CustomEvent("morsesight-exit-focus"));
        return;
      }
      void this.exit();
      return;
    }
    // Swallow normal playback shortcuts while drilling.
    if (event.key === "Tab" || event.code === "Space") {
      event.preventDefault();
      event.stopPropagation();
      if (event.code === "Space" && (this.phase === "awaiting" || this.phase === "feedback")) {
        if (this.mode === "warmup") void this.replay();
      }
      return;
    }
    if (event.metaKey || event.ctrlKey || event.altKey) return;
    event.stopPropagation();

    if (this.phase === "feedback") {
      if (event.key === "Enter" || this.mode === "warmup") {
        event.preventDefault();
        if (event.key === "Enter") void this.advance();
      }
      return;
    }
    if (this.phase !== "awaiting" && this.phase !== "playing") return;

    const prosign = PROSIGN_KEYS[event.key];
    if (prosign && this.lessonProsigns().includes(prosign)) {
      event.preventDefault();
      this.submit(prosign);
      return;
    }
    if (event.key.length !== 1) return;
    event.preventDefault();
    const typed = event.key.toUpperCase();

    if (this.chordPrefix) {
      const combo = this.chordPrefix + typed;
      this.clearChord();
      if (this.lessonProsigns().includes(combo)) {
        this.submit(combo);
      } else {
        this.submit(combo[0]);
      }
      return;
    }

    const startsProsign = this.lessonProsigns().some((symbol) => symbol.startsWith(typed));
    if (startsProsign) {
      this.chordPrefix = typed;
      this.answerEl.textContent = `${typed} ...`;
      const latencyAtFirst = performance.now();
      this.chordTimer = window.setTimeout(() => {
        const prefix = this.chordPrefix;
        this.clearChord();
        if (this.lessonProsigns().includes(prefix)) {
          this.submit(prefix, latencyAtFirst);
        } else {
          this.submit(prefix, latencyAtFirst);
        }
      }, CHORD_MS);
      return;
    }
    this.submit(typed);
  }

  private submit(answer: string | null, at = performance.now()) {
    if (this.phase !== "awaiting" && this.phase !== "playing") return;
    const early = this.phase === "playing";
    this.playToken += 1;
    if (early) this.host.clip.pause();
    window.clearTimeout(this.timeoutTimer);
    this.clearChord();
    const expected = this.sequence[this.index];
    const latencyMs = early ? 0 : Math.max(0, Math.round(at - this.promptEndedAt));
    const normalized = answer ? answer.toUpperCase() : null;
    const correct = normalized === expected;

    if (this.mode === "test") {
      this.items.push({ expected, answer: normalized, latencyMs });
      this.index += 1;
      this.prompt.textContent = "";
      void this.nextPrompt();
      return;
    }

    // Warm up: show feedback and wait.
    this.phase = "feedback";
    if (correct) this.warmupCorrect += 1;
    this.prompt.textContent = expected;
    this.prompt.classList.remove("listening");
    if (correct) {
      this.feedback.textContent = `CORRECT, ${spokenFor(expected)}`;
      this.feedback.classList.add("good");
    } else if (normalized === null) {
      this.feedback.textContent = `IT WAS ${expected}, ${spokenFor(expected)}`;
      this.feedback.classList.add("bad");
    } else {
      this.feedback.textContent = `YOU TYPED ${normalized}. IT WAS ${expected}, ${spokenFor(expected)}`;
      this.feedback.classList.add("bad");
    }
    this.answerEl.textContent = "Press Enter for the next one. REPLAY to hear it again.";
  }

  private async advance() {
    if (this.phase !== "feedback") return;
    this.index += 1;
    await this.nextPrompt();
  }

  private async markWarmupDone() {
    try {
      const profile = await invoke<ProfileView>("mark_warmup_done", { today: this.host.localDate() });
      this.host.setProfile(profile);
    } catch (error) {
      this.host.setStatus(String(error));
    }
  }

  private async recordSessionTime() {
    if (!this.sessionStartedAt) return;
    const seconds = Math.floor((performance.now() - this.sessionStartedAt) / 1000);
    this.sessionStartedAt = 0;
    if (seconds <= 0) return;
    try {
      const profile = await invoke<ProfileView>("record_practice", {
        today: this.host.localDate(),
        seconds,
        lesson: this.lesson,
        runCompleted: false,
      });
      this.host.setProfile(profile);
    } catch (error) {
      this.host.setStatus(String(error));
    }
  }

  private async finish() {
    this.phase = "summary";
    this.playToken += 1;
    await this.recordSessionTime();
    if (this.mode === "warmup") {
      await this.markWarmupDone();
      this.showWarmupSummary();
      return;
    }
    try {
      const recorded = await invoke<RecordedTest>("record_test_result", {
        today: this.host.localDate(),
        lesson: this.lesson,
        items: this.items,
      });
      this.host.setProfile(recorded.profile);
      this.showTestSummary(recorded.result);
    } catch (error) {
      this.host.setStatus(String(error));
      void this.exit();
    }
  }

  private prepareSummary() {
    this.center.classList.add("hidden");
    this.actions.classList.add("hidden");
    this.prosigns.classList.add("hidden");
    this.offer.classList.add("hidden");
    this.summary.innerHTML = "";
    this.summary.classList.remove("hidden");
    this.progress.textContent = "";
  }

  private button(label: string, onClick: () => void, amber = false) {
    const button = document.createElement("button");
    button.type = "button";
    button.textContent = label;
    if (amber) button.classList.add("amber");
    button.addEventListener("click", onClick);
    return button;
  }

  private showWarmupSummary() {
    this.prepareSummary();
    this.title.textContent = `KEY WARM UP, LESSON ${this.lesson}`;
    const head = document.createElement("div");
    head.className = "summary-score";
    head.textContent = `${this.warmupCorrect} / ${this.sequence.length} typed correctly`;
    const note = document.createElement("p");
    note.className = "dim";
    note.textContent = "Warm up is untimed and not graded.";
    const row = document.createElement("div");
    row.className = "drill-actions";
    if (this.pendingTestAfterWarmup) {
      this.pendingTestAfterWarmup = false;
      row.append(this.button("START TEST", () => void this.begin("test"), true));
    } else {
      row.append(this.button("WARM UP AGAIN", () => void this.begin("warmup")));
      if (this.lessonUnlocked(this.lesson)) {
        row.append(this.button("TAKE TEST", () => void this.begin("test"), true));
      }
    }
    row.append(this.button("BACK TO PRACTICE", () => void this.exit()));
    this.summary.append(head, note, row);
  }

  private showTestSummary(result: TestResult) {
    this.prepareSummary();
    this.title.textContent = `KEYBOARD TEST, LESSON ${this.lesson}`;
    const badge = document.createElement("div");
    badge.className = `summary-badge ${result.passed ? "pass" : "again"}`;
    badge.textContent = result.passed ? "PASS" : "TRY AGAIN";
    const score = document.createElement("div");
    score.className = "summary-score";
    score.textContent = `${result.weightedScorePct.toFixed(1)}% weighted`;
    const raw = document.createElement("div");
    raw.className = "dim";
    raw.textContent = `${result.rawAccuracyPct.toFixed(1)}% raw accuracy, ${result.correctItems} of ${result.totalItems} correct, +${result.xpAwarded} XP. Pass mark is 90% weighted.`;
    this.summary.append(badge, score, raw);

    const missed = result.perChar.filter((stat) => stat.misses > 0);
    if (missed.length) {
      const list = document.createElement("div");
      list.className = "summary-misses";
      for (const stat of missed) {
        const line = document.createElement("div");
        const confused = result.confusions
          .filter((item) => item.expected === stat.symbol)
          .map((item) => (item.answered === "skip" ? `skipped ${item.count}` : `typed ${item.answered} ${item.count}`))
          .join(", ");
        line.textContent = `${stat.symbol} (${spokenFor(stat.symbol)}): missed ${stat.misses} of ${stat.attempts}, ${confused}`;
        list.append(line);
      }
      this.summary.append(list);
    }



    const row = document.createElement("div");
    row.className = "drill-actions";
    if (result.passed && this.lesson < 43) {
      row.append(
        this.button(
          "NEXT LESSON",
          () => {
            const next = this.lesson + 1;
            void this.exit().then(() => this.host.loadLesson(next));
          },
          true,
        ),
      );
    }
    row.append(this.button("RETEST", () => void this.begin("test"), !result.passed));
    row.append(this.button("BACK TO PRACTICE", () => void this.exit()));
    this.summary.append(row);
  }

  async exit() {
    this.playToken += 1;
    window.clearTimeout(this.timeoutTimer);
    this.clearChord();
    this.host.clip.pause();
    if (this.phase !== "summary") await this.recordSessionTime();
    this.phase = "idle";
    this.pendingTestAfterWarmup = false;
    this.root.classList.add("hidden");
    this.host.clip.classList.remove("visible");
  }
}
