import { openerAt } from './source/positions.mts';
import { between, frameAt, startsNewLine } from './source/source-file.mts';
import { spanBack, spanForward } from './spans.mts';
import { walkWhile } from '../nullable-returns/model/walk.mts';
import { accessorName, lookup, refAt, valueKind } from './values/values.mts';
import { isComparison, joinsText, usedAsBound, usedLater } from './sinks.mts';
import type {
  CarrierState,
  Context,
  FoundSum,
  Frame,
  Operand,
  SourceFile,
  Span,
  Sum,
} from './sum-types.mts';
import { textAt } from '../../reuse/source/jvm-members.mts';
import type { Token } from '../../reuse/jvm-reuse-types.mts';

const ADDITIVE = ['+', '-'];
const FACTORS = ['+', '-', '*', '/', '%'];
const CLAMPS = new Set([
  'min',
  'max',
  'minOf',
  'maxOf',
  'coerceAtMost',
  'coerceIn',
  'addExact',
  'multiplyExact',
]);

function widened(source: SourceFile, { from, to }: Span): boolean {
  const texts = source.tokens.slice(from, to);
  const cast =
    ['long', 'Long'].includes(texts[1]?.text ?? '') &&
    texts[0]?.text === '(' &&
    texts[2]?.text === ')';
  return (
    cast ||
    texts.some(({ text, kind }) => text === 'toLong' || (kind === 'number' && /[lL]$/u.test(text)))
  );
}

function statementTexts(source: SourceFile, from: number): string[] {
  const { tokens } = source;
  const texts: string[] = [];
  for (const [offset, { text }] of tokens.slice(from).entries()) {
    if (text === ';' || (offset > 0 && startsNewLine(tokens, from + offset))) {
      break;
    }
    texts.push(text);
  }
  return texts;
}

function sentinelSide(state: CarrierState, context: Context, side: Span): boolean {
  const { tokens } = context.source;
  const sentinel = valueKind(state, context, side) !== undefined;
  return sentinel || tokens.slice(side.from, side.to).some(({ text }) => text === '-');
}

function chainStart(tokens: readonly Token[], index: number): number {
  return walkWhile(
    index,
    -2,
    (start) => tokens[start - 1]?.text === '.' && tokens[start - 2]?.kind === 'identifier',
  );
}

function boundCompared(
  state: CarrierState,
  context: Context,
  { start, end }: { start: number; end: number },
): boolean {
  const { source } = context;
  const { tokens } = source;
  const after = isComparison(tokens[end + 1]?.text);
  if (!(after || isComparison(tokens[start - 1]?.text))) {
    return false;
  }
  const side = after ? spanForward(source, end + 2, []) : spanBack(source, start - 2, []);
  return sentinelSide(state, context, side);
}

function accessorEnd(tokens: readonly Token[], index: number, name: string): number | undefined {
  const call = tokens[index + 1]?.text === '(' && tokens[index + 2]?.text === ')';
  if (tokens[index]?.text === name) {
    return index;
  }
  return call && accessorName(textAt(tokens, index)) === name ? index + 2 : undefined;
}

function guardedAt(
  state: CarrierState,
  context: Context,
  { index, name }: { index: number; name: string },
): boolean {
  const { source } = context;
  const { tokens } = source;
  const open = openerAt(source, index);
  const clamped = open >= 0 && CLAMPS.has(textAt(tokens, open - 1));
  const reassigned =
    tokens[index + 1]?.text === '=' &&
    statementTexts(source, index + 2).some((text) => CLAMPS.has(text));
  const end = accessorEnd(tokens, index, name);
  return (
    end !== undefined &&
    (clamped ||
      reassigned ||
      boundCompared(state, context, { start: chainStart(tokens, index), end }))
  );
}

function guarded(
  state: CarrierState,
  context: Scope,
  { name, before }: { name: string; before: number },
): boolean {
  return between(context.frame.open, before).some((index) =>
    guardedAt(state, context, { index, name }),
  );
}

function operandOf(state: CarrierState, context: Context, span: Span): Operand | undefined {
  const ref = refAt(context.source, span.from);
  const kind = ref !== undefined && ref.end === span.to ? lookup(state, context, ref) : undefined;
  return ref === undefined || kind === undefined ? undefined : { name: ref.name, kind };
}

function storedAs(source: SourceFile, expression: Span): string | undefined {
  const { tokens } = source;
  const name = tokens[expression.from - 2];
  const assigned = tokens[expression.from - 1]?.text === '=' && name?.kind === 'identifier';
  return assigned ? name.text : undefined;
}

function reported(
  source: SourceFile,
  { frame, expression }: { frame: Frame; expression: Span },
): boolean {
  if (usedAsBound(source, expression)) {
    return true;
  }
  const stored = storedAs(source, expression);
  return (
    stored !== undefined &&
    usedLater(source, { name: stored, from: expression.to, to: frame.body.to })
  );
}

type Found = { readonly operand: Operand; readonly other: Span };

function firstOperand(
  state: CarrierState,
  context: Context,
  { left, right }: { left: Span; right: Span },
): Found | undefined {
  const onLeft = operandOf(state, context, left);
  if (onLeft !== undefined) {
    return { operand: onLeft, other: right };
  }
  const onRight = operandOf(state, context, right);
  return onRight === undefined ? undefined : { operand: onRight, other: left };
}

function isSafeOperand(
  state: CarrierState,
  context: Scope,
  { operand, other, before }: Found & { before: number },
): boolean {
  return (
    (operand.kind === 'int' && widened(context.source, other)) ||
    guarded(state, context, { name: operand.name, before })
  );
}

type Scope = { readonly source: SourceFile; readonly frame: Frame };

function simpleSum(state: CarrierState, { source, frame }: Scope, index: number): Sum | undefined {
  const operator = textAt(source.tokens, index);
  const additive = operator === '+';
  const context = { source, frame };
  const left = spanBack(source, index - 1, additive ? [] : ADDITIVE);
  const right = spanForward(source, index + 1, additive ? ADDITIVE : FACTORS);
  const whole = {
    from: spanBack(source, index - 1, []).from,
    to: spanForward(source, index + 1, []).to,
  };
  if (additive && joinsText(source, whole)) {
    return undefined;
  }
  const found = firstOperand(state, context, { left, right });
  if (found === undefined || isSafeOperand(state, context, { ...found, before: whole.from })) {
    return undefined;
  }
  return reported(source, { frame, expression: whole })
    ? { operand: found.operand, text: `${text(source, left)} ${operator} ${text(source, right)}` }
    : undefined;
}

function assignedSum(
  state: CarrierState,
  { source, frame }: Scope,
  index: number,
): Sum | undefined {
  const context = { source, frame };
  const left = spanBack(source, index - 1, []);
  const right = spanForward(source, index + 1, []);
  const found = firstOperand(state, context, { left, right });
  const target = source.tokens[index - 1];
  if (
    found === undefined ||
    joinsText(source, right) ||
    target === undefined ||
    target.kind !== 'identifier' ||
    isSafeOperand(state, context, { ...found, other: right, before: left.from })
  ) {
    return undefined;
  }
  const used = usedLater(source, { name: target.text, from: right.to, to: frame.body.to });
  return used
    ? {
        operand: found.operand,
        text: `${text(source, left)} ${textAt(source.tokens, index)} ${text(source, right)}`,
      }
    : undefined;
}

function text(source: SourceFile, { from, to }: Span): string {
  return source.tokens
    .slice(from, to)
    .map((token) => token.text)
    .join('')
    .replaceAll(',', ', ');
}

const BINARY_BEFORE = new Set([')', ']']);

function isBinary(source: SourceFile, index: number): boolean {
  const before = source.tokens[index - 1];
  return (
    before !== undefined &&
    (['identifier', 'number'].includes(before.kind) || BINARY_BEFORE.has(before.text))
  );
}

function sumAt(state: CarrierState, source: SourceFile, index: number): Sum | undefined {
  const operator = textAt(source.tokens, index);
  const binary = (operator === '+' || operator === '*') && isBinary(source, index);
  const compound = operator === '+=' || operator === '*=';
  if (!(binary || compound)) {
    return undefined;
  }
  const frame = frameAt(source, index);
  const read = compound ? assignedSum : simpleSum;
  return frame === undefined ? undefined : read(state, { source, frame }, index);
}

export function findSums(state: CarrierState, source: SourceFile): FoundSum[] {
  const found: FoundSum[] = [];
  for (const [index, token] of source.tokens.entries()) {
    const sum = sumAt(state, source, index);
    if (sum !== undefined) {
      found.push({ line: token.line, ...sum });
    }
  }
  return found;
}
