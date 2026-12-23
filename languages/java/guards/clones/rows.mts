import type { Member } from './members.mts';
import { codeLineNumbers, MINIMUM_LINES, touched, type OutlinedWindow } from './windows.mts';

const PUNCTUATION_ONLY = /^[\s{}()[\];,]*$/;
const ARGUMENT = String.raw`\s*(?:"(?:[^"\\]|\\.)*"|[\w$.]+)\s*`;
const REGISTRATION = new RegExp(
  String.raw`^[\w$.]+\.(?:put|add|register)\(${ARGUMENT}(?:,${ARGUMENT})*\);$`,
);
const BLOCK_BODY = /(?:->|\))\s*\{/;

function isRowMember({ kind, code }: Member): boolean {
  if (kind === 'constant') {
    return !code.includes('{');
  }
  return kind === 'field' && !BLOCK_BODY.test(code);
}

function linesOfMembers(side: OutlinedWindow, isWanted: (member: Member) => boolean): Set<number> {
  const lines = new Set<number>();
  for (const member of touched(side).filter(isWanted)) {
    const last = Math.min(member.end, side.window.endLine);
    for (let line = Math.max(member.start, side.window.line); line <= last; line += 1) {
      lines.add(line);
    }
  }
  return lines;
}

function declarationRows(side: OutlinedWindow): string[] | undefined {
  const headers = linesOfMembers(side, ({ kind }) => kind === 'header');
  const declarations = linesOfMembers(side, isRowMember);
  const rows: string[] = [];
  for (const line of codeLineNumbers(side)) {
    const text = (side.outline.lines[line - 1] ?? '').trim().replaceAll(/\s+/g, ' ');
    if (PUNCTUATION_ONLY.test(text) || headers.has(line)) {
      continue;
    }
    if (!(declarations.has(line) || REGISTRATION.test(text))) {
      return undefined;
    }
    rows.push(text.replace(/[,;]$/, ''));
  }
  return rows;
}

function sharedRows(left: readonly string[], right: readonly string[]): number {
  const unmatched = [...right];
  let shared = 0;
  for (const row of left) {
    const at = unmatched.indexOf(row);
    if (at !== -1) {
      unmatched.splice(at, 1);
      shared += 1;
    }
  }
  return shared;
}

export function isDistinctRows(first: OutlinedWindow, second: OutlinedWindow): boolean {
  const left = declarationRows(first);
  const right = declarationRows(second);
  if (left === undefined || right === undefined) {
    return false;
  }
  const needed = Math.min(MINIMUM_LINES, left.length, right.length);
  return needed > 0 && sharedRows(left, right) < needed;
}
