import type { TomlArray, TomlElement, TomlKey, TomlSection } from '../../typed/fix-types.mts';

type LineRange = { start: number; next: number; content: string };

const HEADER = /^[ \t]*\[\[?([^\]]+)\]\]?[ \t]*(?:#.*)?$/u;
const TOKEN = /"(?:[^"\\\n]|\\.)*"|'[^'\n]*'|#[^\n]*|[^\s,]/gu;
const KEY = /^([ \t]*)("[^"]*"|'[^']*'|[\w.-]+)[ \t]*=[ \t]*/u;
const STRING = /"(?:[^"\\\n]|\\.)*"|'[^'\n]*'/gu;

function unquoted(key: string): string {
  return /^["']/u.test(key) ? key.slice(1, -1) : key;
}

function depthChange(text: string): number {
  const code = text.replaceAll(STRING, '""').replace(/#.*$/u, '');
  return Array.from(code).reduce(
    (depth, character) =>
      depth +
      Number(character === '[' || character === '{') -
      Number(character === ']' || character === '}'),
    0,
  );
}

function lineRanges(text: string): LineRange[] {
  let start = 0;
  return text
    .split(/(?<=\n)/u)
    .filter((raw) => raw !== '')
    .map((raw) => {
      const range = { start, next: start + raw.length, content: raw.replace(/\r?\n$/u, '') };
      start += raw.length;
      return range;
    });
}

function keyAt(
  lines: LineRange[],
  { index, line, match }: { index: number; line: LineRange; match: RegExpExecArray },
  text: string,
): TomlKey & { last: number } {
  let depth = depthChange(line.content.slice(match[0].length));
  let last = index;
  let finalLine = line;
  for (const following of lines.slice(index + 1)) {
    if (depth <= 0) {
      break;
    }
    last += 1;
    finalLine = following;
    depth += depthChange(following.content);
  }
  const valueStart = line.start + match[0].length;
  const end = finalLine.start + finalLine.content.length;
  return {
    key: unquoted(String(match[2])),
    lineStart: line.start,
    lineEnd: finalLine.next,
    valueStart,
    valueEnd: end,
    multiline: last > index,
    source: text.slice(valueStart, end),
    last,
  };
}

export function scanToml(text: string): TomlSection[] {
  const lines = lineRanges(text);
  const sections: TomlSection[] = [{ name: '', start: 0, bodyStart: 0, keys: [] }];
  let skipUntil = -1;
  for (const [index, line] of lines.entries()) {
    const header = HEADER.exec(line.content);
    const match = KEY.exec(line.content);
    if (index <= skipUntil) {
      continue;
    }
    if (header !== null) {
      sections.push({
        name: String(header[1])
          .trim()
          .replaceAll(/\s*\.\s*/gu, '.'),
        start: line.start,
        bodyStart: line.next,
        keys: [],
      });
    } else if (match !== null) {
      const key = keyAt(lines, { index, line, match }, text);
      sections.at(-1)?.keys.push(key);
      skipUntil = key.last;
    }
  }
  return sections;
}

export function arrayElements(text: string, key: TomlKey | undefined): TomlArray | undefined {
  if (key === undefined || text[key.valueStart] !== '[') {
    return undefined;
  }
  const open = key.valueStart;
  const elements: TomlElement[] = [];
  for (const match of text.slice(open + 1, key.valueEnd).matchAll(TOKEN)) {
    const [token = ''] = match;
    const start = open + 1 + match.index;
    if (token === ']') {
      return { open, close: start, elements };
    }
    if (token.startsWith('"') || token.startsWith("'")) {
      elements.push({ start, end: start + token.length, raw: token, value: token.slice(1, -1) });
    } else if (!token.startsWith('#')) {
      return undefined;
    }
  }
  return undefined;
}
