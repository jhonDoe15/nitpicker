import { splitTopLevel } from '../max-value-sums/source/source-file.mts';
import type { Frame, SourceFile, Span } from '../max-value-sums/sum-types.mts';
import { partnerAt } from '../hidden-fields/own-regions.mts';
import type { Token } from '../../reuse/jvm-reuse-types.mts';

function parts(source: SourceFile, open: number): Span[] {
  return splitTopLevel(source, { from: open + 1, to: partnerAt(source, open) });
}

function parameterTypes(source: SourceFile, frame: Frame): (string | undefined)[] {
  return parts(source, frame.open).map(({ from, to }) => {
    const type = source.tokens[to - 2];
    return to - from >= 2 && type?.kind === 'identifier' ? type.text : undefined;
  });
}

function literalType({ kind, text }: Token): string | undefined {
  if (kind === 'string') {
    return 'String';
  }
  if (kind === 'number' && /^\d+$/u.test(text)) {
    return 'int';
  }
  return text === 'true' || text === 'false' ? 'boolean' : undefined;
}

function argumentType(source: SourceFile, caller: Frame, { from, to }: Span): string | undefined {
  const token = source.tokens[from];
  if (to !== from + 1 || token === undefined) {
    return undefined;
  }
  const literal = literalType(token);
  if (literal !== undefined) {
    return literal;
  }
  const index = caller.params.findIndex(({ name }) => name === token.text);
  return index < 0 ? undefined : parameterTypes(source, caller)[index];
}

const DISTINCT = new Set(['String', 'int', 'boolean']);

function isDistinct(type: string | undefined): boolean {
  return type !== undefined && DISTINCT.has(type);
}

type CallSite = { readonly frames: readonly Frame[]; readonly open: number };

export function callTarget(
  source: SourceFile,
  caller: Frame,
  { frames, open }: CallSite,
): Frame | undefined {
  const args = parts(source, open);
  const matching = frames.filter(({ params }) => params.length === args.length);
  if (source.kotlin || matching.length === 0) {
    return matching.length === 1 ? matching[0] : undefined;
  }
  const types = args.map((arg) => argumentType(source, caller, arg));
  const candidates = matching.filter((frame) => {
    const params = parameterTypes(source, frame);
    return types.every((type, index) => {
      const param = params[index];
      return matching.length === 1
        ? type === param || !isDistinct(type) || !isDistinct(param)
        : type !== undefined && type === param;
    });
  });
  return candidates.length === 1 ? candidates[0] : undefined;
}
