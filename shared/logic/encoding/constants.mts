import { literal } from '../terms.mts';
import type { Term } from '../typed/term-types.mts';
import { isExactNumber } from './numbers.mts';

type Decimal = { readonly digits: bigint; readonly places: number };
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

function operandsOf(node: Term, children: readonly Term[]): readonly [string, string] | undefined {
  if (node.bits !== undefined || !children.every((child) => child.bits === undefined)) {
    return undefined;
  }
  const texts = children.map((child) =>
    child.kind === 'literal' && isExactNumber(child) ? child.value : undefined,
  );
  const [left, right] = node.kind === 'unary' ? ['0', ...texts] : texts;
  const isArithmetic = node.kind === 'binary' || (node.kind === 'unary' && node.value === '-');
  return isArithmetic && left !== undefined && right !== undefined ? [left, right] : undefined;
}

function roundedOf(node: Term, children: readonly Term[]): number | undefined {
  const operands = operandsOf(node, children);
  return operands === undefined
    ? undefined
    : OPERATIONS.get(node.value)?.rounded(Number(operands[0]), Number(operands[1]));
}

export function isFiniteConstant(node: Term, children: readonly Term[]): boolean {
  const rounded = roundedOf(node, children);
  return rounded !== undefined && Number.isFinite(rounded);
}

export function foldedConstant(node: Term, children: readonly Term[]): Term {
  const operands = operandsOf(node, children);
  const exact = OPERATIONS.get(node.value)?.exact;
  if (operands === undefined || exact === undefined) {
    return node;
  }
  const rounded = roundedOf(node, children) ?? Number.NaN;
  const folded = literal(String(rounded), node.range);
  const [left, right] = operands;
  const losesSingle = isSingle(Number(left)) && isSingle(Number(right)) && !isSingle(rounded);
  return isExactNumber(folded) &&
    !losesSingle &&
    isSameDecimal(decimalOf(String(rounded)), exact(decimalOf(left), decimalOf(right)))
    ? folded
    : node;
}
