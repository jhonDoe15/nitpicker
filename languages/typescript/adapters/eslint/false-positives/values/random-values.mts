import type TypeScript from 'typescript';
import { parentOf, typescriptApi } from '../../../typed/typescript-program.mts';
import { type Report, calleeName, enclosingFunction } from '../report-nodes.mts';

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
]);

function wordsOf(name: string): string[] {
  return name
    .replaceAll(/([a-z\d])([A-Z])/gu, '$1 $2')
    .replaceAll(/([A-Z]+)([A-Z][a-z])/gu, '$1 $2')
    .toLowerCase()
    .split(/[^a-z\d]+/u);
}

function isSecretName(name: TypeScript.Node | undefined): boolean {
  if (
    name === undefined ||
    !(ts.isIdentifier(name) || ts.isStringLiteral(name) || ts.isPrivateIdentifier(name))
  ) {
    return false;
  }
  return wordsOf(name.text).some((word) => SECRET_WORDS.has(word));
}

function assignedName(target: Node): Node | undefined {
  if (ts.isPropertyAccessExpression(target)) {
    return target.name;
  }
  return ts.isIdentifier(target) ? target : undefined;
}

function storesSecret(value: Node, holder: Node): boolean {
  if (
    ts.isVariableDeclaration(holder) ||
    ts.isPropertyAssignment(holder) ||
    ts.isPropertyDeclaration(holder)
  ) {
    return isSecretName(holder.name);
  }
  if (ts.isBinaryExpression(holder) && holder.operatorToken.kind === ts.SyntaxKind.EqualsToken) {
    return holder.right === value && isSecretName(assignedName(holder.left));
  }
  if (ts.isReturnStatement(holder) || ts.isArrowFunction(holder)) {
    const owner = ts.isArrowFunction(holder) ? holder : enclosingFunction(holder);
    return owner !== undefined && isSecretName(functionName(owner));
  }
  return false;
}

function functionName(owner: TypeScript.FunctionLikeDeclaration): Node | undefined {
  if (owner.name !== undefined) {
    return owner.name;
  }
  const holder = parentOf(owner);
  return holder !== undefined &&
    (ts.isVariableDeclaration(holder) || ts.isPropertyAssignment(holder))
    ? holder.name
    : undefined;
}

type Step = { readonly next: Node | undefined; readonly shapesSecret: boolean };

function stringShaped(value: Node, parent: Node): boolean {
  if (!ts.isPropertyAccessExpression(parent) || parent.expression !== value) {
    return false;
  }
  const call = parentOf(parent);
  return call !== undefined && ts.isCallExpression(call) && STRING_SHAPERS.has(parent.name.text);
}

function step(value: Node, parent: Node): Step {
  if (stringShaped(value, parent)) {
    return { next: undefined, shapesSecret: true };
  }
  if (
    ts.isParenthesizedExpression(parent) ||
    ts.isPrefixUnaryExpression(parent) ||
    ts.isTemplateSpan(parent) ||
    ts.isTemplateExpression(parent) ||
    ts.isAsExpression(parent)
  ) {
    return { next: parent, shapesSecret: false };
  }
  if (ts.isBinaryExpression(parent) && ARITHMETIC.has(parent.operatorToken.kind)) {
    return { next: parent, shapesSecret: false };
  }
  if (ts.isCallExpression(parent) && NUMBER_SHAPERS.has(calleeName(parent) ?? '')) {
    return { next: parent, shapesSecret: false };
  }
  return { next: undefined, shapesSecret: false };
}

export function isRandomOutsideSecrets(report: Report): boolean {
  const member = report.node;
  const call = parentOf(member);
  let value: Node =
    call !== undefined && ts.isCallExpression(call) && call.expression === member ? call : member;
  for (let parent = parentOf(value); parent !== undefined; parent = parentOf(value)) {
    const { next, shapesSecret } = step(value, parent);
    if (shapesSecret) {
      return false;
    }
    if (next === undefined) {
      return !storesSecret(value, parent);
    }
    value = next;
  }
  return true;
}
