import type { Member } from './members.mts';
import { linesOfMember, codeLineNumbers, MINIMUM_LINES, touched } from './windows.mts';
import type { OutlinedWindow } from './windows.mts';

const PUNCTUATION_ONLY = /^[\s{}()[\];,]*$/;
const ARGUMENT = String.raw`\s*(?:"(?:[^"\\]|\\.)*"|[\w$.]+)\s*`;
const REGISTRATION = new RegExp(
  String.raw`^[\w$.]+\.(?:put|add|register)\(${ARGUMENT}(?:,${ARGUMENT})*\);$`,
);
const LITERAL = String.raw`(?:"(?:[^"\\]|\\.)*"|'(?:[^'\\]|\\.)+'|-?\d[\w.]*)`;
const LITERAL_ROW = new RegExp(String.raw`^${LITERAL}(?:\s*,\s*${LITERAL})*\s*[)\]}]*[,;]?$`);
const ROW_END = /[)\]},;]+$/;
const CALL_OPENING = /^[\w$.<>]+\($/;
const BLOCK_BODY = /(?:->|\))\s*\{/;

function isRowMember({ kind, code }: Member): boolean {
  switch (kind) {
    case 'constant':
      return !code.includes('{');
    case 'field':
      return !BLOCK_BODY.test(code);
    case 'header':
    case 'method':
      return false;
  }
}

function linesOfMembers(side: OutlinedWindow, isWanted: (member: Member) => boolean): Set<number> {
  const members = touched(side).filter(isWanted);
  return new Set(members.flatMap((member) => linesOfMember(member, side.window)));
}

type Rows = { readonly texts: readonly string[]; readonly holdsLiterals: boolean };

function isRow(text: string, declared: boolean): boolean {
  return declared || REGISTRATION.test(text) || CALL_OPENING.test(text);
}

function rowsOf(side: OutlinedWindow): Rows | undefined {
  const headers = linesOfMembers(side, ({ kind }) => kind === 'header');
  const declarations = linesOfMembers(side, isRowMember);
  const texts: string[] = [];
  let holdsLiterals = false;
  for (const line of codeLineNumbers(side)) {
    const text = String(side.outline.lines[line - 1])
      .trim()
      .replaceAll(/\s+/g, ' ');
    if (PUNCTUATION_ONLY.test(text) || headers.has(line)) {
      continue;
    }
    const isLiteral = LITERAL_ROW.test(text);
    if (!(isLiteral || isRow(text, declarations.has(line)))) {
      return undefined;
    }
    holdsLiterals ||= isLiteral;
    texts.push(text.replace(isLiteral ? ROW_END : /[,;]$/, ''));
  }
  return { texts, holdsLiterals };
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

function longestSharedRun(left: readonly string[], right: readonly string[]): number {
  let longest = 0;
  let runs: number[] = [];
  for (const row of left) {
    runs = right.map((other, at) => (row === other ? (runs[at - 1] ?? 0) + 1 : 0));
    for (const run of runs) {
      longest = Math.max(longest, run);
    }
  }
  return longest;
}

export function isDistinctRows(first: OutlinedWindow, second: OutlinedWindow): boolean {
  const left = rowsOf(first);
  const right = rowsOf(second);
  if (left === undefined || right === undefined) {
    return false;
  }
  const needed = Math.min(MINIMUM_LINES, left.texts.length, right.texts.length);
  const inOrder = left.holdsLiterals || right.holdsLiterals;
  const shared = (inOrder ? longestSharedRun : sharedRows)(left.texts, right.texts);
  return needed > 0 && shared < needed;
}
