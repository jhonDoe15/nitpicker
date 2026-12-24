import { textAt } from '../../../reuse/source/jvm-members.mts';
import { openerAt, partnerAt } from '../../hidden-fields/own-regions.mts';
import { EQUALITY } from './forms.mts';
import type { SourceFile } from '../../max-value-sums/sum-types.mts';

const GUARD_CALLEE = /null|empty|blank|valid|check|require|assert|verify|present/iu;
const PREDICATE_CALLEE = /^(?:is|has|can|exists|supports)[A-Z]/u;

export type Assigned = { name: string; type: string; open: number; cast: string | undefined };

export type Positions = ReadonlyMap<string, readonly number[]>;

type Range = { readonly start: number; readonly close: number };

type LocalScope = {
  readonly model: { readonly source: SourceFile };
  readonly declared: readonly {
    readonly name: string;
    readonly type: string;
    readonly index: number;
  }[];
};

export function sameCallChecked(source: SourceFile, positions: Positions, site: Range): boolean {
  const { tokens } = source;
  const texts = tokens.slice(site.start, site.close + 1).map(({ text }) => text);
  const candidates = positions.get(textAt(tokens, site.start));
  const earlier = candidates?.filter((index) => index < site.start);
  return (
    true ===
    earlier?.some((index) => {
      const matches = texts.every((text, offset) => tokens[index + offset]?.text === text);
      const after = textAt(tokens, index + texts.length);
      return matches && EQUALITY.has(after) && tokens[index + texts.length + 1]?.text === 'null';
    })
  );
}

function comparedToNull({ tokens }: SourceFile, { start, close }: Range): boolean {
  return (
    (EQUALITY.has(textAt(tokens, close + 1)) && textAt(tokens, close + 2) === 'null') ||
    (EQUALITY.has(textAt(tokens, start - 1)) && textAt(tokens, start - 2) === 'null')
  );
}

function isGuardArgument(source: SourceFile, at: number): boolean {
  const { tokens } = source;
  const argument =
    ['(', ','].includes(textAt(tokens, at - 1)) && [')', ','].includes(textAt(tokens, at + 1));
  const callee = textAt(tokens, openerAt(source, at) - 1);
  return argument && (GUARD_CALLEE.test(callee) || PREDICATE_CALLEE.test(callee));
}

export function isGuard(source: SourceFile, at: number): boolean {
  const { tokens } = source;
  const before = textAt(tokens, at - 1);
  const after = textAt(tokens, at + 1);
  return (
    comparedToNull(source, { start: at, close: at }) ||
    after === 'instanceof' ||
    before === 'assert' ||
    isGuardArgument(source, at)
  );
}

function castBefore(
  source: SourceFile,
  start: number,
): { equals: number; cast?: string | undefined } {
  const { tokens, partner } = source;
  if (tokens[start - 1]?.text !== ')') {
    return { equals: start - 1 };
  }
  const open = partnerAt(source, start - 1);
  const inside = tokens.slice(open + 1, start - 1);
  const isType =
    inside.length > 0 &&
    inside.every((token) => token.kind === 'identifier' || '.<>[]?'.includes(token.text));
  return isType ? { equals: open - 1, cast: inside.at(-1)?.text } : { equals: -1 };
}

function declaredType(scope: LocalScope, name: string, equals: number): string | undefined {
  const local = scope.declared.findLast((each) => each.name === name && each.index <= equals - 1);
  const inferred = textAt(scope.model.source.tokens, equals - 2) === 'var' ? 'var' : undefined;
  return local?.type ?? inferred;
}

export function assignedLocal(scope: LocalScope, site: Range): Assigned | undefined {
  const { tokens } = scope.model.source;
  const { equals, cast } = castBefore(scope.model.source, site.start);
  const target = tokens[equals - 1];
  const open = openerAt(scope.model.source, equals - 1);
  const whole = textAt(tokens, equals) === '=' && textAt(tokens, site.close + 1) === ';';
  if (!whole || target?.kind !== 'identifier' || textAt(tokens, open) !== '{') {
    return undefined;
  }
  const type = declaredType(scope, target.text, equals);
  return type === undefined ? undefined : { name: target.text, type, open, cast };
}

export function inPlaceCheck(source: SourceFile, site: Range): boolean {
  const { tokens } = source;
  const argument =
    textAt(tokens, site.start - 1) === '(' &&
    textAt(tokens, site.close + 1) === ')' &&
    GUARD_CALLEE.test(textAt(tokens, openerAt(source, site.start) - 1));
  return comparedToNull(source, site) || argument;
}
