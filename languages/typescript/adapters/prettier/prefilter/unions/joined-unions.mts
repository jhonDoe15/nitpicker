import { indentOf } from '../../../../conventions/layout-measures.mts';

const MEMBER = /^\s*\| /u;
const PLAIN_LINE = /^[\x20-\x7E]*$/u;
const COMMENT = /\/[/*]/u;

type Texts = { readonly text: string; readonly split: string; readonly width: number };

function membersAt(lines: readonly string[], start: number): string[] {
  const first = lines[start] ?? '';
  if (!MEMBER.test(first)) {
    return [];
  }
  const indent = indentOf(first);
  const rest = lines.slice(start);
  const end = rest.findIndex((line) => !MEMBER.test(line) || indentOf(line) !== indent);
  const isLastOnOneLine = indentOf(rest[end] ?? '') <= indent;
  return isLastOnOneLine ? rest.slice(0, end) : [];
}

function isJoinOf(members: readonly string[], line: string): boolean {
  const joined = members.map((member) => member.trim().slice('| '.length)).join(' | ');
  return (
    members.length > 1 &&
    line === ' '.repeat(indentOf(members[0] ?? '')) + joined &&
    PLAIN_LINE.test(line) &&
    !COMMENT.test(line)
  );
}

function needsOwnLine(before: string, line: string, width: number): boolean {
  return line.length <= width && before.length + 1 + line.trim().length > width;
}

/**
 * Whether the only difference between a script and oxfmt's print of it is that some unions, which oxfmt writes with
 * one member per line, stand on a single line of their own. That is how Prettier prints a union that is too long for
 * the line it starts on and fits on the next one.
 */
export function differsOnlyInJoinedUnions({ text, split, width }: Texts): boolean {
  const splitLines = split.split('\n');
  let position = 0;
  let before = '';
  for (const line of text.split('\n')) {
    const isSame = line === splitLines[position];
    const members = isSame ? [line] : membersAt(splitLines, position);
    if (!(isSame || (isJoinOf(members, line) && needsOwnLine(before, line, width)))) {
      return false;
    }
    position += members.length;
    before = line;
  }
  return position === splitLines.length;
}
