import { print } from '../../logic/print.mts';
import { term } from '../../logic/terms.mts';
import { isOneOf, present, rebuild } from '../tree/nodes.mts';
import type { TreeNode } from '../tree/tree-types.mts';
import type { Term } from '../../logic/typed/term-types.mts';
import { GO_INTEGERS } from './integer-types.mts';
import { LITERAL_KIND, literalTerm } from './literals/literals.mts';

export type TermContext = {
  readonly locals: { readonly get: (name: string) => Term | undefined };
  readonly parameters: ReadonlyMap<string, Term>;
  readonly strictEquality: boolean;
};

type Converter = (node: TreeNode, children: Term[], context: TermContext) => Term | undefined;

const UNARY = 'unary';
const IS_NOT = 'is not';

const BINARY_KIND = 'binary';

const INTEGER_TYPES = new Set([
  'int',
  'long',
  'short',
  'byte',
  'Int',
  'Long',
  'Short',
  'Byte',
  ...GO_INTEGERS,
]);
const LOGICAL = new Set(['&&', '||']);
const EQUALITY = new Map([
  ['==', '==='],
  ['!=', '!=='],
  ['is', '==='],
  [IS_NOT, '!=='],
]);
const EXTREMES = new Map([
  ['min', '<='],
  ['max', '>='],
  ['minOf', '<='],
  ['maxOf', '>='],
]);
const MATH_OWNERS = new Set(['Math', 'StrictMath']);
const PLAIN_CHAR = /^'(?<char>[^\\'])'$/u;
const INTEGER_TEXT = /^-?\d+$/u;
const ARITHMETIC = new Set(['+', '-', '*', '/', '%']);
const COMPARISONS = new Set(['==', '!=', '<', '<=', '>', '>=']);
const POSITIVE = new Map([
  ['!=', '=='],
  ['!==', '==='],
  [IS_NOT, 'is'],
]);
const SYMMETRIC = new Set(['==', '===', 'is']);
const SINGLETONS = new Set(['null']);

export function isIntegerType(type: TreeNode | undefined): boolean {
  return type?.kind === 'type' && isOneOf(INTEGER_TYPES, type.value);
}

function isMathOwner(owner: TreeNode | undefined): boolean {
  return owner?.kind === 'name' && MATH_OWNERS.has(owner.text ?? owner.value ?? '');
}

function extremeName(callee: TreeNode): string | undefined {
  if (callee.kind === 'name' && callee.binding === 'free') {
    return callee.text ?? callee.value;
  }
  return callee.kind === 'member' && isMathOwner(callee.children[0]) ? callee.value : undefined;
}

function extremeOf(node: TreeNode, [, ...operands]: readonly Term[]): Term | undefined {
  const name = extremeName(present(node.children[0]));
  const relation = name === undefined ? undefined : EXTREMES.get(name);
  const [left, right] = operands;
  if (relation === undefined || operands.length !== 2 || !left || !right) {
    return undefined;
  }
  return term('conditional', undefined, [term(BINARY_KIND, relation, [left, right]), left, right]);
}

function isArithmetic(value: string | undefined, children: readonly Term[]): boolean {
  return isOneOf(ARITHMETIC, value) && children.some((child) => child.kind !== LITERAL_KIND);
}

function isIntegral(child: Term): boolean {
  return (
    child.integer === true ||
    (child.kind === LITERAL_KIND && INTEGER_TEXT.test(String(child.value)))
  );
}

function valueAtom(built: Term): Term {
  const integral = built.children.every((child) => isIntegral(child));
  const atom = term('name', `#value ${print(built)}`);
  return integral ? { ...atom, integer: true } : atom;
}

function charCode(operand: Term, source: TreeNode | undefined): Term {
  const char =
    source?.literal === 'char'
      ? PLAIN_CHAR.exec(String(source.value))?.groups?.['char']
      : undefined;
  return char === undefined ? operand : term(LITERAL_KIND, String(char.codePointAt(0)));
}

function isIdentityTest(node: TreeNode): boolean {
  return (
    (node.value === 'is' || node.value === IS_NOT) &&
    !node.children.some((child) => isOneOf(SINGLETONS, child.literal))
  );
}

function printedOperand(operand: Term, source: TreeNode | undefined): string {
  return source?.kind === LITERAL_KIND
    ? `${String(source.literal)}:${String(source.value)}`
    : print(operand);
}

function opaqueTerm(node: TreeNode, operands: readonly Term[]): Term {
  const written = present(node.value);
  const positive = POSITIVE.get(written);
  const relation = positive ?? written;
  const printed = operands.map((operand, index) => printedOperand(operand, node.children[index]));
  const sides = SYMMETRIC.has(relation) ? printed.toSorted() : printed;
  const atom = term('name', `#opaque ${relation} ${sides.join(' ')}`);
  return positive === undefined ? atom : term(UNARY, '!', [atom]);
}

function strictOperator(value: string | undefined, context: TermContext): string | undefined {
  const strict = context.strictEquality && value !== undefined ? EQUALITY.get(value) : undefined;
  return strict ?? value;
}

function comparedOperands(node: TreeNode, operands: readonly Term[]): readonly Term[] {
  return isOneOf(COMPARISONS, node.value)
    ? operands.map((operand, index) => charCode(operand, node.children[index]))
    : operands;
}

function operatorTerm(node: TreeNode, sides: Term[], context: TermContext): Term {
  if (isIdentityTest(node)) {
    return opaqueTerm(node, sides);
  }
  if (isArithmetic(node.value, sides)) {
    return valueAtom(term(BINARY_KIND, node.value, sides));
  }
  return term(BINARY_KIND, strictOperator(node.value, context), sides);
}

function binaryTerm(node: TreeNode, operands: Term[], context: TermContext): Term | undefined {
  if (isOneOf(LOGICAL, node.value)) {
    return term('logical', node.value, operands);
  }
  const [left, right] = comparedOperands(node, operands);
  return left === undefined || right === undefined
    ? undefined
    : operatorTerm(node, [left, right], context);
}

const TERMS: Readonly<Record<string, Converter>> = {
  literal: (node) => literalTerm(node),
  name: (node, _children, context) => {
    if (node.binding === 'free') {
      return term('name', `free:${String(node.value)}`);
    }
    if (node.value === undefined) {
      return undefined;
    }
    return context.locals.get(node.value) ?? context.parameters.get(node.value);
  },
  this: () => term('this'),
  member: (node, children) => term('member', node.value, children),
  index: (_node, children) => term('index', undefined, children),
  call: (node, children) => extremeOf(node, children) ?? term('call', undefined, children),
  unary: (node, children) => {
    if (node.value === '-' && isArithmetic(node.value, children)) {
      return valueAtom(term(UNARY, '-', children));
    }
    return node.value === '!' || node.value === '-' ? term(UNARY, node.value, children) : undefined;
  },
  binary: (node, children, context) => binaryTerm(node, children, context),
  conditional: (_node, children) => term('conditional', undefined, children),
};

function allBuilt(children: readonly (Term | undefined)[]): children is Term[] {
  return children.every((child) => child !== undefined);
}

function termOf(
  node: TreeNode,
  children: (Term | undefined)[],
  context: TermContext,
): Term | undefined {
  const convert = Object.hasOwn(TERMS, node.kind) ? TERMS[node.kind] : undefined;
  if (convert === undefined || !allBuilt(children)) {
    return undefined;
  }
  const built = convert(node, children, context);
  if (built === undefined) {
    return built;
  }
  return node.unstable === true ? term('call', undefined, [built]) : built;
}

export function logicTerm(root: TreeNode, context: TermContext): Term | undefined {
  return rebuild(root, (node: TreeNode, children: (Term | undefined)[]) =>
    termOf(node, children, context),
  );
}
