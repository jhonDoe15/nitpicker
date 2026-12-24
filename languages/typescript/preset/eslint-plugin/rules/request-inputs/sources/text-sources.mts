import type TypeScript from 'typescript';
import { ts } from '../../typed/typescript-views.mts';
import { castFindings, leafFindings, schemaProblems } from '../fields/schema-fields.mts';
import type { Checker, Finding, Located } from '../problem-types.mts';
import { nameOf } from '../bindings/import-bindings.mts';
import { ENVIRONMENT, factoryProblems } from './env-factories.mts';
import { isRebound } from '../bindings/rebound.mts';
import { declarationOf, importOf, resolvedExpression } from '../bindings/ts-nodes.mts';

export type ParseOperands = {
  readonly schema: TypeScript.Node | undefined;
  readonly input: TypeScript.Expression | undefined;
};
const VITE_ENVIRONMENT = 'vite environment';
type Kind = typeof ENVIRONMENT | typeof VITE_ENVIRONMENT | 'params' | 'query';
type Text = {
  readonly kind: Kind;
  readonly name?: string | undefined;
  readonly keys?: readonly string[] | undefined;
};

const MAX_SOURCE_DEPTH = 6;
const SEARCH_PARAMS = 'URL search parameters';
const PROCESS_MODULES = new Set<string | undefined>(['process', 'node:process']);
const ENV_OWNERS = new Set(['process', 'Bun']);
const IS_ENVIRONMENT: Record<Kind, boolean> = {
  [ENVIRONMENT]: true,
  [VITE_ENVIRONMENT]: true,
  params: false,
  query: false,
};
const VITE_FLAGS = new Set<string | undefined>(['DEV', 'PROD', 'SSR']);

type Access = TypeScript.PropertyAccessExpression | TypeScript.ElementAccessExpression;

function accessedName(node: Access): string | undefined {
  if (ts.isPropertyAccessExpression(node)) {
    return node.name.text;
  }
  const key = node.argumentExpression;
  return ts.isStringLiteralLike(key) ? key.text : undefined;
}

function isGlobal(node: TypeScript.Identifier): boolean {
  if (isRebound(node) || declarationOf(node, undefined) !== undefined) {
    return false;
  }
  const binding = importOf(node);
  return binding === undefined || PROCESS_MODULES.has(binding.source);
}

function environmentMember(node: Access): Kind | undefined {
  if (accessedName(node) !== 'env') {
    return undefined;
  }
  const owner = node.expression;
  if (ts.isMetaProperty(owner)) {
    return VITE_ENVIRONMENT;
  }
  return ts.isIdentifier(owner) && ENV_OWNERS.has(owner.text) && isGlobal(owner)
    ? ENVIRONMENT
    : undefined;
}

function identifierText(
  node: TypeScript.Identifier,
  checker: Checker,
  depth: number,
): Text | undefined {
  if (node.text === 'searchParams') {
    return { kind: 'params' };
  }
  if (isRebound(node)) {
    return undefined;
  }
  const binding = importOf(node);
  if (binding !== undefined) {
    return PROCESS_MODULES.has(binding.source) && binding.imported === 'env'
      ? { kind: ENVIRONMENT }
      : undefined;
  }
  return textOf(resolvedExpression(node, checker), checker, depth + 1);
}

function isBuiltIn(kind: Kind, name: string | undefined): boolean {
  return kind === VITE_ENVIRONMENT && VITE_FLAGS.has(name);
}

function isWholeEnvironment({ kind, name, keys }: Text): boolean {
  return IS_ENVIRONMENT[kind] && name === undefined && keys === undefined;
}

function memberText(node: Access, checker: Checker, depth: number): Text | undefined {
  const environment = environmentMember(node);
  if (environment !== undefined) {
    return { kind: environment };
  }
  const name = accessedName(node);
  if (name === 'searchParams') {
    return { kind: 'params' };
  }
  const owner = textOf(node.expression, checker, depth + 1);
  return owner !== undefined && isWholeEnvironment(owner) && !isBuiltIn(owner.kind, name)
    ? { kind: owner.kind, name }
    : undefined;
}

function isFromEntries({ name, expression }: TypeScript.PropertyAccessExpression): boolean {
  return name.text === 'fromEntries' && ts.isIdentifier(expression) && expression.text === 'Object';
}

function paramsRead(
  params: Text,
  method: string,
  first: TypeScript.Expression | undefined,
): Text | undefined {
  if (method !== 'get') {
    return method === 'entries' ? params : undefined;
  }
  const name = first !== undefined && ts.isStringLiteralLike(first) ? first.text : undefined;
  return { kind: 'query', name };
}

function callText(
  call: TypeScript.CallExpression,
  checker: Checker,
  depth: number,
): Text | undefined {
  const callee = call.expression;
  if (!ts.isPropertyAccessExpression(callee)) {
    return undefined;
  }
  const [first] = call.arguments;
  if (isFromEntries(callee)) {
    return textOf(first, checker, depth + 1)?.kind === 'params' ? { kind: 'query' } : undefined;
  }
  const params = textOf(callee.expression, checker, depth + 1);
  return params?.kind === 'params' ? paramsRead(params, callee.name.text, first) : undefined;
}

type Entry = { readonly key?: string | undefined; readonly value: TypeScript.Node };

function entryOf(entry: TypeScript.ObjectLiteralElementLike): Entry | undefined {
  if (ts.isSpreadAssignment(entry)) {
    return { value: entry.expression };
  }
  if (ts.isPropertyAssignment(entry)) {
    const key = nameOf(entry.name);
    return key === undefined ? undefined : { key, value: entry.initializer };
  }
  return ts.isShorthandPropertyAssignment(entry)
    ? { key: entry.name.text, value: entry.name }
    : undefined;
}

function literalText(
  literal: TypeScript.ObjectLiteralExpression,
  checker: Checker,
  depth: number,
): Text | undefined {
  const entries = literal.properties.map((property) => {
    const entry = entryOf(property);
    const found = entry === undefined ? undefined : textOf(entry.value, checker, depth + 1);
    return found === undefined || found.kind === 'params'
      ? undefined
      : { key: entry?.key, kind: found.kind };
  });
  const [first] = entries;
  if (first === undefined || !entries.every((each) => each !== undefined)) {
    return undefined;
  }
  const keys = entries.map((each) => each.key);
  return {
    kind: first.kind,
    keys: keys.every((key) => key !== undefined) ? keys : undefined,
  };
}

function wrappedExpression(node: TypeScript.Node): TypeScript.Expression | undefined {
  if (ts.isBinaryExpression(node)) {
    const operator = node.operatorToken.kind;
    return operator === ts.SyntaxKind.QuestionQuestionToken ||
      operator === ts.SyntaxKind.BarBarToken
      ? node.left
      : undefined;
  }
  return ts.isAsExpression(node) || ts.isSatisfiesExpression(node) || ts.isNonNullExpression(node)
    ? node.expression
    : undefined;
}

function constructedText({ expression }: TypeScript.NewExpression): Text | undefined {
  return ts.isIdentifier(expression) && expression.text === 'URLSearchParams'
    ? { kind: 'params' }
    : undefined;
}

function textOf(
  node: TypeScript.Node | undefined,
  checker: Checker,
  depth: number,
): Text | undefined {
  return node === undefined || depth > MAX_SOURCE_DEPTH
    ? undefined
    : textBehind(node, checker, depth);
}

function textBehind(node: TypeScript.Node, checker: Checker, depth: number): Text | undefined {
  if (ts.isParenthesizedExpression(node)) {
    return textOf(node.expression, checker, depth);
  }
  if (ts.isIdentifier(node)) {
    return identifierText(node, checker, depth);
  }
  if (ts.isPropertyAccessExpression(node) || ts.isElementAccessExpression(node)) {
    return memberText(node, checker, depth);
  }
  if (ts.isCallExpression(node)) {
    return callText(node, checker, depth);
  }
  if (ts.isObjectLiteralExpression(node)) {
    return literalText(node, checker, depth);
  }
  if (ts.isNewExpression(node)) {
    return constructedText(node);
  }
  return textOf(wrappedExpression(node), checker, depth + 1);
}

function supplied(found: Text, field: string): boolean {
  const [key = field] = field.split('.');
  return !isBuiltIn(found.kind, key) && (found.keys === undefined || found.keys.includes(key));
}

function parsedFindings(schema: TypeScript.Node, found: Text, checker: Checker): Finding[] {
  const fields = schemaProblems(schema, checker)?.filter((each) => supplied(found, each.field));
  return fields ?? (found.name === undefined ? [] : leafFindings(found.name, schema, checker));
}

export function castProblems(
  call: TypeScript.CallExpression,
  operands: ParseOperands | undefined,
  checker: Checker,
): Located[] {
  if (operands?.schema === undefined) {
    return factoryProblems(call, checker);
  }
  const { schema, input } = operands;
  const found = textOf(input, checker, 0);
  if (found === undefined || found.kind === 'params') {
    return [];
  }
  const findings = parsedFindings(schema, found, checker);
  return castFindings(findings, found.kind === 'query' ? SEARCH_PARAMS : ENVIRONMENT, call);
}
