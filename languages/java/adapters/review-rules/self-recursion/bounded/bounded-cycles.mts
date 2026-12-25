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

function wholeParameters(source: SourceFile, frame: Frame): string[] {
  const { tokens, kotlin } = source;
  const spans = splitTopLevel(source, {
    from: frame.open + 1,
    to: partnerAt(source, frame.open),
  });
  return frame.params.flatMap(({ name }, index) => {
    const { from, to } = spans[index] ?? { from: 0, to: 0 };
    const at = tokens.findIndex((token, place) => place >= from && token.text === name);
    const type = at < to ? textAt(tokens, kotlin ? at + 2 : at - 1) : '';
    return WHOLE_TYPES.has(type) ? [name] : [];
  });
}

function givenFor(
  source: SourceFile,
  { params }: Frame,
  { from, to }: Span,
): { name: string | undefined; value: Span } {
  const isNamed = source.kotlin && textAt(source.tokens, from + 1) === '=';
  const name = textAt(source.tokens, from);
  return isNamed
    ? {
        name: params.some((param) => param.name === name) ? name : undefined,
        value: { from: from + 2, to },
      }
    : { name: undefined, value: { from, to } };
}

function handedOn(source: SourceFile, call: Call, counter: string): Handed | undefined {
  const open = call.index + 1;
  const spans = splitTopLevel(source, { from: open + 1, to: partnerAt(source, open) });
  const handed = spans.flatMap((span, index): Handed[] => {
    const { name, value } = givenFor(source, call.target, span);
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
