import {
  reachable,
  reachesLimit,
  withoutCycles,
  type HandedOn,
} from '../../../../../../shared/lists/cycles/counted-cycles.mts';
import { textAt } from '../../../reuse/source/jvm-members.mts';
import { splitTopLevel } from '../../max-value-sums/source/source-file.mts';
import { partnerAt } from '../../max-value-sums/source/positions.mts';
import type { Frame, SourceFile, Span } from '../../max-value-sums/sum-types.mts';
import type { Call } from '../calls.mts';
import { stepFrom } from './counts.mts';
import { stopsAtLimit } from './guards.mts';
import { startsAgain } from './left-out.mts';
import { isSteady } from './steady-counters.mts';

type Handed = Omit<HandedOn<string>, 'isStopped'>;
type Start = { readonly node: Frame; readonly counter: string };

const WHOLE_TYPES = new Set(['int', 'long', 'short', 'byte', 'Int', 'Long', 'Short', 'Byte']);

function wholeParameters({ tokens, kotlin }: SourceFile, { open, params }: Frame): string[] {
  return params.flatMap(({ name }) => {
    const at = tokens.findIndex(({ text }, place) => place > open && text === name);
    return WHOLE_TYPES.has(textAt(tokens, kotlin ? at + 2 : at - 1)) ? [name] : [];
  });
}

function givenFor(
  { tokens, kotlin }: SourceFile,
  { from, to }: Span,
): { name: string | undefined; value: Span } {
  return kotlin && textAt(tokens, from + 1) === '='
    ? { name: textAt(tokens, from), value: { from: from + 2, to } }
    : { name: undefined, value: { from, to } };
}

function handedOn(source: SourceFile, call: Call, counter: string): Handed | undefined {
  const open = call.index + 1;
  const spans = splitTopLevel(source, { from: open + 1, to: partnerAt(source, open) });
  const handed = spans.flatMap((span, index): Handed[] => {
    const { name, value } = givenFor(source, span);
    const step = stepFrom(source, value, counter);
    const next = name ?? call.target.params[index]?.name;
    return step === undefined || next === undefined ? [] : [{ counter: next, step }];
  });
  return handed.length === 1 ? handed[0] : undefined;
}

function isBoundedFrom(source: SourceFile, cycle: readonly Call[], start: Start): boolean {
  return reachesLimit(cycle, start, (call, counter) => {
    const { source: frame, index } = call;
    const isCounter =
      wholeParameters(source, frame).includes(counter) && isSteady(source, frame, counter);
    const handed = isCounter ? handedOn(source, call, counter) : undefined;
    return (
      handed && {
        ...handed,
        isStopped: stopsAtLimit(source, { frame, call: index }, counter),
      }
    );
  });
}

export function withoutBounded(source: SourceFile, calls: readonly Call[]): Call[] {
  return withoutCycles(calls, (cycle) => {
    const node = cycle[0]?.source;
    return (
      node !== undefined &&
      !startsAgain(source, node, reachable(node, calls)) &&
      node.params.some(({ name }) => isBoundedFrom(source, cycle, { node, counter: name }))
    );
  });
}
