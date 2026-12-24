import type TypeScript from 'typescript';
import { parentOf, typescriptApi } from '../../../typed/typescript-program.mts';
import { type Report, ancestorsOf, calleeName } from '../report-nodes.mts';
import {
  ACRONYM_TO_WORD,
  LOWER_TO_UPPER_CASE,
} from '../../../../../../shared/patterns/text-patterns.mts';

type Node = TypeScript.Node;

const ts = typescriptApi();

const SECRET_WORDS = new Set([
  'id',
  'ids',
  'uid',
  'uuid',
  'guid',
  'identifier',
  'token',
  'key',
  'nonce',
  'secret',
  'salt',
  'password',
  'otp',
  'code',
  'hash',
  'session',
  'sid',
  'csrf',
  'apikey',
  'sessionid',
  'userid',
]);

const STRING_SHAPERS = new Set(['toString', 'slice', 'substring', 'substr', 'padStart', 'padEnd']);
const NUMBER_SHAPERS = new Set([
  'Math.floor',
  'Math.round',
  'Math.ceil',
  'Math.trunc',
  'Math.abs',
  'Math.min',
  'Math.max',
  'Number',
  'parseInt',
]);
const ARITHMETIC = new Set([
  ts.SyntaxKind.PlusToken,
  ts.SyntaxKind.MinusToken,
  ts.SyntaxKind.AsteriskToken,
  ts.SyntaxKind.SlashToken,
  ts.SyntaxKind.PercentToken,
  ts.SyntaxKind.AsteriskAsteriskToken,
  ts.SyntaxKind.BarToken,
  ts.SyntaxKind.AmpersandToken,
  ts.SyntaxKind.CaretToken,
  ts.SyntaxKind.LessThanLessThanToken,
  ts.SyntaxKind.GreaterThanGreaterThanToken,
  ts.SyntaxKind.GreaterThanGreaterThanGreaterThanToken,
]);
const COMPARISONS = new Set([
  ts.SyntaxKind.LessThanToken,
  ts.SyntaxKind.LessThanEqualsToken,
  ts.SyntaxKind.GreaterThanToken,
  ts.SyntaxKind.GreaterThanEqualsToken,
  ts.SyntaxKind.EqualsEqualsToken,
  ts.SyntaxKind.EqualsEqualsEqualsToken,
  ts.SyntaxKind.ExclamationEqualsToken,
  ts.SyntaxKind.ExclamationEqualsEqualsToken,
]);

type Outcome = 'drop' | 'keep' | Node;

function wordsOf(name: string): string[] {
  return name
    .replaceAll(LOWER_TO_UPPER_CASE, '$1 $2')
    .replaceAll(ACRONYM_TO_WORD, '$1 $2')
    .toLowerCase()
    .split(/[^a-z\d]+/u);
}

function isSecretText(text: string): boolean {
  function singulars(word: string): string[] {
    return [word, word.replace(/s$/u, ''), word.replace(/es$/u, '')];
  }
  return wordsOf(text).some((word) => singulars(word).some((form) => SECRET_WORDS.has(form)));
}

function named(name: Node | undefined): Outcome {
  if (
    name === undefined ||
    !(ts.isIdentifier(name) || ts.isStringLiteral(name) || ts.isPrivateIdentifier(name))
  ) {
    return 'keep';
  }
  return isSecretText(name.text) ? 'keep' : 'drop';
}

function assignedName(target: Node): Node | undefined {
  if (ts.isPropertyAccessExpression(target)) {
    return target.name;
  }
  return ts.isIdentifier(target) ? target : undefined;
}

function functionName(owner: Node): Node | undefined {
  if (ts.isFunctionLike(owner) && owner.name !== undefined) {
    return owner.name;
  }
  const holder = parentOf(owner);
  return holder !== undefined &&
    (ts.isVariableDeclaration(holder) || ts.isPropertyAssignment(holder))
    ? holder.name
    : undefined;
}

function functionResult(owner: Node | undefined): Outcome {
  if (owner === undefined) {
    return 'keep';
  }
  const name = functionName(owner);
  if (name !== undefined) {
    return named(name);
  }
  const holder = parentOf(owner);
  return holder !== undefined &&
    ts.isCallExpression(holder) &&
    holder.arguments.some((item) => item === owner)
    ? holder
    : 'keep';
}

const PASS_THROUGH_KINDS = new Set<TypeScript.SyntaxKind>([
  ts.SyntaxKind.ParenthesizedExpression,
  ts.SyntaxKind.PrefixUnaryExpression,
  ts.SyntaxKind.TemplateSpan,
  ts.SyntaxKind.TemplateExpression,
  ts.SyntaxKind.AsExpression,
  ts.SyntaxKind.TypeAssertionExpression,
  ts.SyntaxKind.NonNullExpression,
  ts.SyntaxKind.SatisfiesExpression,
  ts.SyntaxKind.ArrayLiteralExpression,
]);

function isPassThrough(value: Node, parent: Node): boolean {
  return (
    PASS_THROUGH_KINDS.has(parent.kind) ||
    (ts.isConditionalExpression(parent) && parent.condition !== value)
  );
}

function callStep(value: Node, call: TypeScript.CallExpression): Outcome {
  const callee = calleeName(call) ?? '';
  if (call.expression === value || callee === 'String') {
    return 'keep';
  }
  if (NUMBER_SHAPERS.has(callee)) {
    return call;
  }
  return isSecretText(callee) ? 'keep' : 'drop';
}

function binaryStep(value: Node, binary: TypeScript.BinaryExpression): Outcome {
  const operator = binary.operatorToken.kind;
  if (ARITHMETIC.has(operator)) {
    return binary;
  }
  if (COMPARISONS.has(operator)) {
    return 'drop';
  }
  const assigns =
    operator >= ts.SyntaxKind.FirstAssignment && operator <= ts.SyntaxKind.LastAssignment;
  return assigns && binary.right === value ? named(assignedName(binary.left)) : 'keep';
}

function isConsumed(value: Node, parent: Node): boolean {
  return (
    ts.isExpressionStatement(parent) ||
    ts.isIfStatement(parent) ||
    ts.isWhileStatement(parent) ||
    (ts.isConditionalExpression(parent) && parent.condition === value) ||
    (ts.isElementAccessExpression(parent) && parent.argumentExpression === value)
  );
}

function bindingStep(parent: Node): Outcome {
  if (
    ts.isVariableDeclaration(parent) ||
    ts.isPropertyAssignment(parent) ||
    ts.isPropertyDeclaration(parent)
  ) {
    return named(parent.name);
  }
  if (ts.isReturnStatement(parent)) {
    return functionResult(ancestorsOf(parent).find((ancestor) => ts.isFunctionLike(ancestor)));
  }
  return ts.isArrowFunction(parent) ? functionResult(parent) : 'keep';
}

function step(value: Node, parent: Node): Outcome {
  if (isPassThrough(value, parent)) {
    return parent;
  }
  if (isConsumed(value, parent)) {
    return 'drop';
  }
  if (ts.isPropertyAccessExpression(parent)) {
    return STRING_SHAPERS.has(parent.name.text) ? 'keep' : 'drop';
  }
  if (ts.isCallExpression(parent)) {
    return callStep(value, parent);
  }
  return ts.isBinaryExpression(parent) ? binaryStep(value, parent) : bindingStep(parent);
}

export function isRandomOutsideSecrets(report: Report): boolean {
  const member = report.node;
  const call = parentOf(member);
  const start =
    call !== undefined && ts.isCallExpression(call) && call.expression === member ? call : member;
  let value: Node = start;
  for (const parent of ancestorsOf(start)) {
    if (parent !== parentOf(value)) {
      continue;
    }
    const outcome = step(value, parent);
    if (typeof outcome === 'string') {
      return outcome === 'drop';
    }
    value = outcome;
  }
  return false;
}
