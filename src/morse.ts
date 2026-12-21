export const MORSE: Record<string, string> = {
  A: ".-",
  B: "-...",
  C: "-.-.",
  D: "-..",
  E: ".",
  F: "..-.",
  G: "--.",
  H: "....",
  I: "..",
  J: ".---",
  K: "-.-",
  L: ".-..",
  M: "--",
  N: "-.",
  O: "---",
  P: ".--.",
  Q: "--.-",
  R: ".-.",
  S: "...",
  T: "-",
  U: "..-",
  V: "...-",
  W: ".--",
  X: "-..-",
  Y: "-.--",
  Z: "--..",
  "0": "-----",
  "1": ".----",
  "2": "..---",
  "3": "...--",
  "4": "....-",
  "5": ".....",
  "6": "-....",
  "7": "--...",
  "8": "---..",
  "9": "----.",
  "/": "-..-.",
  "?": "..--..",
  ".": ".-.-.-",
  ",": "--..--",
  BT: "-...-",
  AS: ".-...",
  HH: "........",
  AR: ".-.-.",
  KN: "-.--.",
  SK: "...-.-",
  BK: "-...-.-",
  KA: "-.-.-",
  SOS: "...---...",
};

export const PROSIGNS = new Set(["BT", "AS", "HH", "AR", "KN", "SK", "BK", "KA", "SOS"]);

export function patternFor(symbol: string): string {
  return MORSE[symbol] ?? "";
}

export function isProsign(symbol: string): boolean {
  return PROSIGNS.has(symbol);
}

export function tileLabel(symbol: string): string {
  if (symbol === "/") return "/";
  return symbol;
}
