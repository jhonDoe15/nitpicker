import { literal } from '../terms.mts';
import type { Term } from '../typed/term-types.mts';
import { isExactNumber } from './numbers.mts';

type Decimal = { readonly digits: bigint; readonly places: number };
type Operands = readonly [string, string];
type Operation = {
  readonly rounded: (left: number, right: number) => number;
  readonly exact?: (left: Decimal, right: Decimal) => Decimal;
};

const TEN = 10n;

function digitsAt({ digits, places }: Decimal, wanted: number): bigint {
  return digits * TEN ** BigInt(wanted - places);
}

function aligned(join: (left: bigint, right: bigint) => bigint): NonNullable<Operation['exact']> {
  return (left, right) => {
    const places = Math.max(left.places, right.places);
    return { digits: join(digitsAt(left, places), digitsAt(right, places)), places };
  };
}

const OPERATIONS = new Map<string | undefined, Operation>([
  ['+', { rounded: (left, right) => left + right, exact: aligned((left, right) => left + right) }],
  ['-', { rounded: (left, right) => left - right, exact: aligned((left, right) => left - right) }],
  [
    '*',
    {
      rounded: (left, right) => left * right,
      exact: (left, right) => ({
        digits: left.digits * right.digits,
        places: left.places + right.places,
      }),
    },
  ],
  ['/', { rounded: (left, right) => left / right }],
  ['%', { rounded: (left, right) => left % right }],
]);

function decimalOf(text: string): Decimal {
  const [whole = '', fraction = ''] = text.split('.');
  return { digits: BigInt(`${whole}${fraction}`), places: fraction.length };
}

function isSameDecimal(left: Decimal, right: Decimal): boolean {
  const places = Math.max(left.places, right.places);
  return digitsAt(left, places) === digitsAt(right, places);
}

function isSingle(value: number): boolean {
  return Math.fround(value) === value;
}

function isArithmetic({ kind, value }: Term): boolean {
  return kind === 'binary' || (kind === 'unary' && value === '-');
}

function operandsOf(node: Term, children: readonly Term[]): Operands | undefined {
  if (!isArithmetic(node) || [node, ...children].some(({ bits }) => bits !== undefined)) {
    return undefined;
  }
  const texts = children.map((child) =>
    child.kind === 'literal' && isExactNumber(child) ? child.value : undefined,
  );
  const [left, right] = node.kind === 'unary' ? ['0', ...texts] : texts;
  return left === undefined || right === undefined ? undefined : [left, right];
}

function roundedOf({ rounded }: Operation, [left, right]: Operands): number {
  return rounded(Number(left), Number(right));
}

function losesSingle(operands: Operands, rounded: number): boolean {
  return operands.every((operand) => isSingle(Number(operand))) && !isSingle(rounded);
}

export function isFiniteConstant(node: Term, children: readonly Term[]): boolean {
  const operands = operandsOf(node, children);
  const operation = OPERATIONS.get(node.value);
  return (
    operands !== undefined &&
    operation !== undefined &&
    Number.isFinite(roundedOf(operation, operands))
  );
}

export function foldedConstant(node: Term, children: readonly Term[]): Term {
  const operands = operandsOf(node, children);
  const operation = OPERATIONS.get(node.value);
  if (operands === undefined || operation?.exact === undefined) {
    return node;
  }
  const rounded = roundedOf(operation, operands);
  const folded = literal(String(rounded), node.range);
  const [left, right] = operands;
  return isExactNumber(folded) &&
    !losesSingle(operands, rounded) &&
    isSameDecimal(decimalOf(String(rounded)), operation.exact(decimalOf(left), decimalOf(right)))
    ? folded
    : node;
}
