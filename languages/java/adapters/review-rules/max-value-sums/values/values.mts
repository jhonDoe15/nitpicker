import { textAt } from '../../../reuse/source/jvm-members.mts';
import { topLevelIndexes } from '../source/walk.mts';
import type {
  CarrierState,
  Context,
  Frame,
  NumberKind,
  Ref,
  SourceFile,
  Span,
} from '../sum-types.mts';

const MAX_NAMES = new Map<string, NumberKind>([
  ['Integer.MAX_VALUE', 'int'],
  ['Int.MAX_VALUE', 'int'],
  ['Long.MAX_VALUE', 'long'],
]);
const INT_MAX = 2n ** 31n - 1n;
const LONG_MAX = 2n ** 63n - 1n;
const MEMBER = 'member';
const NOT_A_REFERENCE = new Set(['(', '[', '::', '++', '--']);

function literalKind(text: string): NumberKind | undefined {
  const digits = text.replaceAll('_', '').replace(/[lL]$/u, '');
  if (!/^(?:0[xX][\da-fA-F]+|\d+)$/u.test(digits)) {
    return undefined;
  }
  const value = BigInt(digits);
  if (value === INT_MAX) {
    return 'int';
  }
  return value === LONG_MAX ? 'long' : undefined;
}

export function accessorName(name: string): string {
  const stripped = /^(?:get|is)([A-Z].*)$/u.exec(name)?.[1];
  return stripped === undefined ? name : stripped.charAt(0).toLowerCase() + stripped.slice(1);
}

function chainAt(tokens: SourceFile['tokens'], index: number): { parts: string[]; at: number } {
  const parts: string[] = [];
  const positions = [index];
  let at = index;
  for (const position of positions) {
    if (tokens[position]?.kind === 'identifier') {
      parts.push(tokens[position].text);
      at = position + 1;
      const chained =
        tokens[position + 1]?.text === '.' && tokens[position + 2]?.kind === 'identifier';
      positions.push(...(chained ? [position + 2] : []));
    }
  }
  return { parts, at };
}

function qualifierOf(parts: readonly string[]): string {
  if (parts.length === 1) {
    return 'none';
  }
  if (parts.length === 2 && parts[0] === 'this') {
    return 'this';
  }
  return parts.slice(0, -1).every((part) => /^[A-Z]/u.test(part)) ? 'type' : MEMBER;
}

type Named = Pick<Ref, 'name' | 'callee' | 'qualifier'>;

function namedBy(parts: readonly string[], accessor: boolean): Named {
  const last = parts.reduce((_, part) => part, '');
  return accessor
    ? { name: accessorName(last), callee: last, qualifier: MEMBER }
    : { name: last, callee: '', qualifier: qualifierOf(parts) };
}

export function refAt(source: SourceFile, index: number): Ref | undefined {
  const { tokens } = source;
  const { parts, at } = chainAt(tokens, index);
  const accessor = textAt(tokens, at) === '(' && textAt(tokens, at + 1) === ')';
  if (parts.length === 0 || (!accessor && NOT_A_REFERENCE.has(textAt(tokens, at)))) {
    return undefined;
  }
  return {
    ...namedBy(parts, accessor),
    max: MAX_NAMES.get(parts.join('.')),
    start: index,
    end: at + (accessor ? 2 : 0),
  };
}

const NOT_A_TYPE = new Set([
  'return',
  'new',
  'throw',
  'else',
  'case',
  'in',
  'is',
  'as',
  'do',
  'yield',
  'assert',
  'instanceof',
  'throws',
]);
const KOTLIN_DECLARES = new Set(['val', 'var']);

function follows({ tokens }: SourceFile, index: number): boolean {
  const before = textAt(tokens, index - 1);
  const named = tokens[index - 1]?.kind === 'identifier' && !NOT_A_TYPE.has(before);
  const generic = before === '>' && textAt(tokens, index + 1) === '=';
  return (named || generic) && textAt(tokens, index - 2) !== '.';
}

function declaresAt(source: SourceFile, index: number): boolean {
  const before = textAt(source.tokens, index - 1);
  if (source.kotlin) {
    return KOTLIN_DECLARES.has(before);
  }
  const array = before === ']' && textAt(source.tokens, index - 2) === '[';
  return array || follows(source, index);
}

function declaresLocal(source: SourceFile, frame: Frame, name: string): boolean {
  const first = frame.body.from + 1;
  return source.tokens
    .slice(first, frame.body.to)
    .some((token, offset) => token.text === name && declaresAt(source, first + offset));
}

function declaredInFile(
  state: CarrierState,
  source: SourceFile,
  { name, callee }: Ref,
): NumberKind | undefined {
  if (callee === '') {
    return state.files.get(source.file)?.get(name);
  }
  return source.frames.some((frame) => frame.name === callee)
    ? state.fields.get(callee)
    : undefined;
}

function frameKind(
  state: CarrierState,
  frame: Frame | undefined,
  key: string,
): NumberKind | undefined {
  return frame === undefined ? undefined : state.frames.get(frame)?.get(key);
}

function isShadowed({ source, frame }: Context, name: string): boolean {
  return (
    frame !== undefined &&
    (frame.params.some((param) => param.name === name) || declaresLocal(source, frame, name))
  );
}

function unqualified(
  state: CarrierState,
  context: Context,
  { name, qualifier }: Ref,
): NumberKind | undefined {
  const { source, frame } = context;
  const own = state.files.get(source.file)?.get(name);
  if (qualifier === 'this') {
    return own;
  }
  const local = frameKind(state, frame, name);
  if (local !== undefined || isShadowed(context, name)) {
    return local;
  }
  return own ?? (source.kotlin ? state.topLevel.get(name) : undefined);
}

export function lookup(state: CarrierState, context: Context, ref: Ref): NumberKind | undefined {
  if (ref.max !== undefined) {
    return ref.max;
  }
  if (ref.qualifier === 'type') {
    return state.fields.get(ref.name);
  }
  if (ref.qualifier === MEMBER) {
    const paged = frameKind(state, context.frame, `.${ref.name}`);
    return paged ?? declaredInFile(state, context.source, ref);
  }
  return unqualified(state, context, ref);
}

function plainKind(
  state: CarrierState,
  context: Context,
  { from, to }: Span,
): NumberKind | undefined {
  const { tokens } = context.source;
  const first = tokens[from];
  if (to - from === 1 && first?.kind === 'number') {
    return literalKind(first.text);
  }
  const ref = refAt(context.source, from);
  return ref !== undefined && ref.end === to ? lookup(state, context, ref) : undefined;
}

function branchesOf(source: SourceFile, span: Span): Span[] {
  const top = [...topLevelIndexes(source, span)];
  const question = top.find((index) => textAt(source.tokens, index) === '?') ?? span.to;
  const colon = top.find((index) => index > question && textAt(source.tokens, index) === ':');
  return colon === undefined
    ? []
    : [
        { from: question + 1, to: colon },
        { from: colon + 1, to: span.to },
      ];
}

export function valueKind(
  state: CarrierState,
  context: Context,
  span: Span,
): NumberKind | undefined {
  const branches = branchesOf(context.source, span);
  return (
    plainKind(state, context, span) ??
    branches.map((branch) => plainKind(state, context, branch)).find((kind) => kind !== undefined)
  );
}
