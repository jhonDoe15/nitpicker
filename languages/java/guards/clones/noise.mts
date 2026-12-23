import { isForwardingOnly } from './forwarders.mts';
import type { Member } from './members.mts';
import { isDistinctRows } from './rows.mts';
import { codeLineNumbers, MINIMUM_LINES, touched } from './windows.mts';
import type { OutlinedWindow, Window } from './windows.mts';

function holds(member: Member, { line, endLine }: Window): boolean {
  return member.start <= line && endLine <= member.end;
}

function isBelowMemberMinimum(side: OutlinedWindow): boolean {
  const lines = codeLineNumbers(side);
  if (lines.length === 0) {
    return true;
  }
  const members = touched(side);
  if (members.some((member) => member.kind !== 'header' && holds(member, side.window))) {
    return false;
  }
  let whole = 0;
  let largest = 0;
  for (const member of members) {
    const inside = lines.filter((line) => member.start <= line && line <= member.end).length;
    largest = Math.max(largest, inside);
    const isWhole = member.kind !== 'header' && member.start >= side.window.line;
    whole += isWhole && member.end <= side.window.endLine ? inside : 0;
  }
  return Math.max(largest, whole) < MINIMUM_LINES;
}

export function isCloneNoise(first: OutlinedWindow, second: OutlinedWindow): boolean {
  const sides = [first, second];
  return (
    sides.every(isBelowMemberMinimum) ||
    sides.every(isForwardingOnly) ||
    isDistinctRows(first, second)
  );
}
