import type TypeScript from 'typescript';
import { ts } from '../../typed/typescript-views.mts';
import { leafProblem, schemaProblems } from '../fields/schema-fields.mts';
import type { Checker, Finding, Located } from '../problem-types.mts';
import { nameOf } from '../bindings/import-bindings.mts';
import { isRebound } from '../bindings/rebound.mts';
import {
  declarationOf,
  importOf,
  isFromPackage,
  resolvedExpression,
} from '../bindings/ts-nodes.mts';

export type ParseOperands = {
  readonly schema: TypeScript.Node | undefined;
  readonly input: TypeScript.Expression | undefined;
};
type Kind = 'environment' | 'vite environment' | 'params' | 'query';
type Text = {
  readonly kind: Kind;
  readonly name?: string | undefined;
  readonly keys?: readonly string[] | undefined;
};

const MAX_SOURCE_DEPTH = 6;
const ENVIRONMENT = 'environment';
const SEARCH_PARAMS = 'URL search parameters';
const PROCESS_MODULES = new Set<string | undefined>(['process', 'node:process']);
const ENV_OWNERS = new Set(['process', 'Bun']);
const VITE_FLAGS = new Set<string | undefined>(['DEV', 'PROD', 'SSR']);
const ENV_FACTORIES = ['@t3-oss/env-core', '@t3-oss/env-nextjs', '@t3-oss/env-nuxt'];
const ENV_SECTIONS = new Set<string | undefined>(['server', 'client', 'shared']);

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
    return 'vite environment';
  }
  return ts.isIdentifier(owner) && ENV_OWNERS.has(owner.text) && isGlobal(owner)
    ? 'environment'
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
      ? { kind: 'environment' }
      : undefined;
  }
  return textOf(resolvedExpression(node, checker), checker, depth + 1);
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
  const variable =
    (owner?.kind === 'environment' || owner?.kind === 'vite environment') &&
    owner.name === undefined &&
    owner.keys === undefined;
  const builtIn = owner?.kind === 'vite environment' && VITE_FLAGS.has(name);
  return variable && !builtIn ? { kind: owner.kind, name } : undefined;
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
  const method = callee.name.text;
  const owner = callee.expression;
  const [first] = call.arguments;
  if (method === 'fromEntries' && ts.isIdentifier(owner) && owner.text === 'Object') {
    return textOf(first, checker, depth + 1)?.kind === 'params' ? { kind: 'query' } : undefined;
  }
  const params = textOf(owner, checker, depth + 1);
  if (params?.kind !== 'params') {
    return undefined;
  }
  if (method === 'get') {
    const name = first !== undefined && ts.isStringLiteralLike(first) ? first.text : undefined;
    return { kind: 'query', name };
  }
  return method === 'entries' ? params : undefined;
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

function textOf(
  node: TypeScript.Node | undefined,
  checker: Checker,
  depth: number,
): Text | undefined {
  if (node === undefined || depth > MAX_SOURCE_DEPTH) {
    return undefined;
  }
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
    return ts.isIdentifier(node.expression) && node.expression.text === 'URLSearchParams'
      ? { kind: 'params' }
      : undefined;
  }
  return textOf(wrappedExpression(node), checker, depth + 1);
}

function supplied(found: Text, field: string): boolean {
  const [key = field] = field.split('.');
  const builtIn = found.kind === 'vite environment' && VITE_FLAGS.has(key);
  return !builtIn && (found.keys === undefined || found.keys.includes(key));
}

function casts(findings: Finding[], source: string, anchor: TypeScript.Node): Located[] {
  return findings
    .filter((finding) => finding.problem.cast === true)
    .map((finding) => ({ ...finding, source, binding: anchor }));
}

function leaf(field: string, node: TypeScript.Node, checker: Checker): Finding[] {
  const problem = leafProblem(node, checker);
  return problem === undefined ? [] : [{ field, node, problem }];
}

function sectionFields(section: TypeScript.ObjectLiteralElementLike, checker: Checker): Finding[] {
  if (!(ts.isPropertyAssignment(section) && ENV_SECTIONS.has(nameOf(section.name)))) {
    return [];
  }
  const fields = section.initializer;
  if (!ts.isObjectLiteralExpression(fields)) {
    return [];
  }
  return fields.properties.flatMap((field) => {
    const name = ts.isPropertyAssignment(field) ? nameOf(field.name) : undefined;
    return name === undefined || !ts.isPropertyAssignment(field)
      ? []
      : leaf(name, field.initializer, checker);
  });
}

function factoryProblems(call: TypeScript.CallExpression, checker: Checker): Located[] {
  const callee = ts.isIdentifier(call.expression) ? call.expression : undefined;
  const [options] = call.arguments;
  if (!isFromPackage(callee, ENV_FACTORIES) || options === undefined) {
    return [];
  }
  const sections = ts.isObjectLiteralExpression(options) ? options.properties : [];
  const findings = sections.flatMap((section) => sectionFields(section, checker));
  return casts(findings, ENVIRONMENT, call);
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
  const fields = schemaProblems(schema, checker)?.filter((each) => supplied(found, each.field));
  const findings = fields ?? (found.name === undefined ? [] : leaf(found.name, schema, checker));
  return casts(findings, found.kind === 'query' ? SEARCH_PARAMS : ENVIRONMENT, call);
}
