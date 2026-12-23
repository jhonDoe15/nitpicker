import type { Member } from './members.mts';
import { codeLineNumbers, MINIMUM_LINES, touched, type OutlinedWindow } from './windows.mts';

const PUNCTUATION_ONLY = /^[\s{}()[\];,]*$/;
const REGISTRATION =
  /^[\w$.]+\.(?:put|add|register)\((?:\s*(?:"(?:[^"\\]|\\.)*"|[\w$.]+)\s*,?)+\);$/;

function isHeaderLine(members: readonly Member[], line: number): boolean {
  return members.some(
    (member) => member.kind === 'header' && member.start <= line && line <= member.end,
  );
}

function isDeclarationRow(members: readonly Member[], line: number, text: string): boolean {
  return (
    REGISTRATION.test(text) ||
    members.some(
      (member) =>
        (member.kind === 'field' || member.kind === 'constant') &&
        member.start <= line &&
        line <= member.end,
    )
  );
}

function declarationRows(side: OutlinedWindow): string[] | undefined {
  const members = touched(side);
  const rows: string[] = [];
  for (const line of codeLineNumbers(side)) {
    const text = (side.outline.lines[line - 1] ?? '').trim().replaceAll(/\s+/g, ' ');
    if (PUNCTUATION_ONLY.test(text) || isHeaderLine(members, line)) {
      continue;
    }
    if (!isDeclarationRow(members, line, text)) {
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
