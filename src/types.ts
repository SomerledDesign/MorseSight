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
}
