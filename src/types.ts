export type TokenKind = "char" | "space";

export interface Token {
  kind: TokenKind;
  symbol: string;
  display: string;
}

export interface TokenizeResult {
  tokens: Token[];
  skipped: string[];
}

export interface HelpCue {
  atToken: number;
  text: string;
}

export interface LessonParse {
  tokens: Token[];
  skipped: string[];
  title: string | null;
  chars: string[];
  mode: string | null;
  gapMs: number | null;
  cwChars: string[];
  flashChars: string[];
  helpCues: HelpCue[];
  meta: Record<string, string>;
}

export interface TutorialInfo {
  id: string;
  path: string;
  lesson: number | null;
  title: string;
  chars: string[];
  source: string;
}

export interface LoadedTutorial {
  info: TutorialInfo;
  text: string;
  parse: LessonParse;
}

export interface Settings {
  mediaRoot: string | null;
  speed: string;
  lukaFlash: boolean;
  gapMs: number;
  highlight: boolean;
  active: string[];
  trouble: string[];
  groupCount: number;
  groupSize: number;
  queueText: string;
}

export interface SpeedPack {
  id: string;
  wpm: number;
  path: string;
  flashAvailable: boolean;
  cwSymbols: string[];
  flashSymbols: string[];
}

export interface MediaScan {
  mediaRoot: string;
  usingDemo: boolean;
  usingBundled: boolean;
  speeds: SpeedPack[];
}

export interface ResolvedClip {
  symbol: string;
  filename: string;
  path: string;
  exists: boolean;
  flashRequested: boolean;
  flashUsed: boolean;
  fallback: boolean;
}

export interface Bootstrap {
  settings: Settings;
  scan: MediaScan;
  baseSymbols: string[];
  tutorials: TutorialInfo[];
}

export type Confidence = "none" | "keep_drilling" | "getting_close" | "ready_for_test";

export interface LessonProgressView {
  lesson: number;
  practiceRuns: number;
  practiceSeconds: number;
  confidence: Confidence;
  passed: boolean;
  bestScore: number | null;
  xp: number;
  unlocked: boolean;
}

export interface ProfileView {
  slug: string;
  name: string;
  today: string;
  todaySeconds: number;
  dailyGoalSeconds: number;
  goalMetToday: boolean;
  currentStreakDays: number;
  bestStreakDays: number;
  freePlay: boolean;
  xp: number;
  currentLesson: number;
  unlockedThrough: number;
  rank: string;
  rankIndex: number;
  lessonsReady: number;
  lessonsPassed: number;
  keyboardWarmupDone: boolean;
  lessons: LessonProgressView[];
}

export interface ProfileSummary {
  slug: string;
  name: string;
  active: boolean;
}
