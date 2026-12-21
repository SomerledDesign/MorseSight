const ELEMENTS: Record<string, number[]> = {
  A: [0, 1],
  B: [1, 0, 0, 0],
  C: [1, 0, 1, 0],
  D: [1, 0, 0],
  E: [0],
  F: [0, 0, 1, 0],
  G: [1, 1, 0],
  H: [0, 0, 0, 0],
  I: [0, 0],
  J: [0, 1, 1, 1],
  K: [1, 0, 1],
  L: [0, 1, 0, 0],
  M: [1, 1],
  N: [1, 0],
  O: [1, 1, 1],
  P: [0, 1, 1, 0],
  Q: [1, 1, 0, 1],
  R: [0, 1, 0],
  S: [0, 0, 0],
  T: [1],
  U: [0, 0, 1],
  V: [0, 0, 0, 1],
  W: [0, 1, 1],
  X: [1, 0, 0, 1],
  Y: [1, 0, 1, 1],
  Z: [1, 1, 0, 0],
  "0": [1, 1, 1, 1, 1],
  "1": [0, 1, 1, 1, 1],
  "2": [0, 0, 1, 1, 1],
  "3": [0, 0, 0, 1, 1],
  "4": [0, 0, 0, 0, 1],
  "5": [0, 0, 0, 0, 0],
  "6": [1, 0, 0, 0, 0],
  "7": [1, 1, 0, 0, 0],
  "8": [1, 1, 1, 0, 0],
  "9": [1, 1, 1, 1, 0],
  "/": [1, 0, 0, 1, 0],
  "?": [0, 0, 1, 1, 0, 0],
  ".": [0, 1, 0, 1, 0, 1],
  ",": [1, 1, 0, 0, 1, 1],
  BT: [1, 0, 0, 0, 1],
  AS: [0, 1, 0, 0, 0],
  HH: [0, 0, 0, 0, 0, 0, 0, 0],
  AR: [0, 1, 0, 1, 0],
  KN: [1, 0, 1, 1, 0],
  SK: [0, 0, 0, 1, 0, 1],
  BK: [1, 0, 0, 0, 1, 0, 1],
  KA: [1, 0, 1, 0, 1],
  SOS: [0, 0, 0, 1, 1, 1, 0, 0, 0],
};

export const PROSIGNS = new Set(["BT", "AS", "HH", "AR", "KN", "SK", "BK", "KA", "SOS"]);

export function spokenFromElements(elements: number[]): string {
  return elements
    .map((element, index) => {
      if (element === 1) return "dah";
      return index === elements.length - 1 ? "dit" : "di";
    })
    .join("-");
}

export function spokenFor(symbol: string): string {
  const elements = ELEMENTS[symbol];
  return elements ? spokenFromElements(elements) : "";
}

export function isProsign(symbol: string): boolean {
  return PROSIGNS.has(symbol);
}

export function tileLabel(symbol: string): string {
  if (symbol === "/") return "/";
  return symbol;
}
