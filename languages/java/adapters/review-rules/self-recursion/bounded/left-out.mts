import { textAt } from '../../../reuse/source/jvm-members.mts';
import { splitTopLevel } from '../../max-value-sums/source/source-file.mts';
import { partnerAt } from '../../max-value-sums/source/positions.mts';
import type { Frame, SourceFile } from '../../max-value-sums/sum-types.mts';

function argumentCount(source: SourceFile, open: number): number {
  return splitTopLevel(source, { from: open + 1, to: partnerAt(source, open) }).length;
}

function leavesOut(source: SourceFile, index: number): Frame[] {
  const open = index + 1;
  const name = textAt(source.tokens, index);
  const named = source.frames.filter((frame) => frame.name === name);
  if (textAt(source.tokens, open) !== '(' || named.some((frame) => frame.open === open)) {
    return [];
  }
  const given = argumentCount(source, open);
  return named.some(({ params }) => params.length === given)
    ? []
    : named.filter(({ params }) => params.length > given);
}

export function startsAgain(
  source: SourceFile,
  member: Frame,
  reached: ReadonlySet<Frame>,
): boolean {
  return (
    source.kotlin &&
    [member, ...reached].some(({ body }) =>
      source.tokens
        .slice(body.from, body.to)
        .some((_, offset) =>
          leavesOut(source, body.from + offset).some((frame) => reached.has(frame)),
        ),
    )
  );
}
