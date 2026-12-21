/**
 * Client-side view of the PGN-style lesson markup.
 *
 * The Queue Window keeps the full source text (tags included) as the single
 * source of truth. The clean practice view shows only the lines that are sent.
 * These helpers mirror the Rust parser in src-tauri/src/lesson.rs: a line that
 * starts with `[` is a tag, `#` starts a comment, and `[help] ... [/help]`
 * blocks are notes. None of them are ever sent as CW.
 */

type LineKind = "markup" | "practice";

interface ClassifiedLine {
  text: string;
  kind: LineKind;
}

function classify(source: string): ClassifiedLine[] {
  const lines = source.split(/\r?\n/);
  const out: ClassifiedLine[] = [];
  let inHelpBlock = false;
  for (const line of lines) {
    const trimmed = line.trim();
    const lower = trimmed.toLowerCase();
    if (inHelpBlock) {
      out.push({ text: line, kind: "markup" });
      if (lower === "[/help]") inHelpBlock = false;
      continue;
    }
    if (lower === "[help]") {
      inHelpBlock = true;
      out.push({ text: line, kind: "markup" });
      continue;
    }
    if (trimmed.startsWith("#") || trimmed.startsWith("[")) {
      out.push({ text: line, kind: "markup" });
      continue;
    }
    out.push({ text: line, kind: "practice" });
  }
  // Blank lines that sit next to tags only separate the markup; hide them so
  // the clean view shows the practice groups without gaps left by removed tags.
  const isTag = (index: number) =>
    index >= 0 && index < out.length && out[index].kind === "markup" && out[index].text.trim() !== "";
  for (let i = 0; i < out.length; i += 1) {
    if (out[i].kind !== "practice" || out[i].text.trim() !== "") continue;
    let before = i - 1;
    while (before >= 0 && out[before].kind === "practice" && out[before].text.trim() === "") before -= 1;
    let after = i + 1;
    while (after < out.length && out[after].kind === "practice" && out[after].text.trim() === "") after += 1;
    if (isTag(before) || isTag(after) || before < 0 || after >= out.length) {
      out[i] = { text: out[i].text, kind: "markup" };
    }
  }
  return out;
}

/** The practice lines only, with tags, comments, and help blocks removed. */
export function practiceView(source: string): string {
  const practice = classify(source)
    .filter((line) => line.kind === "practice")
    .map((line) => line.text);
  while (practice.length && practice[0].trim() === "") practice.shift();
  while (practice.length && practice[practice.length - 1].trim() === "") practice.pop();
  return practice.join("\n");
}

/**
 * Fold edits made in the clean practice view back into the full source,
 * leaving every tag, comment, and help cue where it was.
 */
export function mergePracticeView(source: string, edited: string): string {
  const lines = classify(source);
  const practiceIdx = lines
    .map((line, index) => (line.kind === "practice" ? index : -1))
    .filter((index) => index >= 0);
  // Leading and trailing blank lines are hidden in the clean view; keep them as they are.
  let first = 0;
  let last = practiceIdx.length;
  while (first < last && lines[practiceIdx[first]].text.trim() === "") first += 1;
  while (last > first && lines[practiceIdx[last - 1]].text.trim() === "") last -= 1;
  const slots = practiceIdx.slice(first, last);
  const editedLines = edited === "" ? [] : edited.split(/\r?\n/);

  if (slots.length === 0) {
    if (editedLines.length === 0) return source;
    const base = source.replace(/\s+$/, "");
    return (base ? `${base}\n\n` : "") + editedLines.join("\n") + "\n";
  }

  const slotSet = new Set(slots);
  const lastSlot = slots[slots.length - 1];
  const result: string[] = [];
  let next = 0;
  lines.forEach((line, index) => {
    if (!slotSet.has(index)) {
      result.push(line.text);
      return;
    }
    if (next < editedLines.length) {
      result.push(editedLines[next]);
      next += 1;
    }
    if (index === lastSlot) {
      while (next < editedLines.length) {
        result.push(editedLines[next]);
        next += 1;
      }
    }
  });
  return result.join("\n");
}
