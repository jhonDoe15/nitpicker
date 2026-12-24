import { textAt } from '../../../reuse/source/jvm-members.mts';
import type { BackwardStep, BareSource, ForwardStep, Span } from '../sum-types.mts';
import { partnerAt } from './positions.mts';

const CLOSERS_ONLY = new Set([')', ']', '}']);
const ANGLE_STEPS = new Map([
  ['<', 1],
  ['>', -1],
]);

export function* forward(source: BareSource, from: number): Generator<ForwardStep> {
  const positions = [from];
  for (const index of positions) {
    if (index < source.tokens.length) {
      const partner = partnerAt(source, index);
      const group = partner > index;
      const end = group ? partner + 1 : index + 1;
      yield { index, end, group };
      positions.push(end);
    }
  }
}

export function* backward(source: BareSource, last: number): Generator<BackwardStep> {
  const positions = [last];
  for (const index of positions) {
    if (index >= 0) {
      const partner = partnerAt(source, index);
      const group =
        CLOSERS_ONLY.has(textAt(source.tokens, index)) && partner >= 0 && partner < index;
      const start = group ? partner : index;
      yield { index, start, group };
      positions.push(start - 1);
    }
  }
}

export function angleStep(text: string): number {
  return ANGLE_STEPS.get(text) ?? 0;
}

export function between(from: number, to: number): number[] {
  return [...Array(Math.max(0, to - from)).keys()].map((offset) => from + offset);
}

export function splitTopLevel(source: BareSource, { from, to }: Span): Span[] {
  const parts: Span[] = [];
  let start = from;
  let angle = 0;
  for (const { index, end } of forward(source, from)) {
    if (index >= to) {
      break;
    }
    const text = textAt(source.tokens, index);
    angle += angleStep(text);
    if (text === ',' && angle <= 0 && end === index + 1) {
      parts.push({ from: start, to: index });
      start = index + 1;
    }
  }
  return start < to ? [...parts, { from: start, to }] : parts;
}

export function* topLevelIndexes(source: BareSource, { from, to }: Span): Generator<number> {
  for (const { index } of forward(source, from)) {
    if (index >= to) {
      return;
    }
    yield index;
  }
}
