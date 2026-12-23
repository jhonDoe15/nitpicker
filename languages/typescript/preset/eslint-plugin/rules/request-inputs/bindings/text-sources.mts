import type TypeScript from 'typescript';
import { ts } from '../../typed/typescript-views.mts';
import { leafProblem, schemaProblems } from '../fields/schema-fields.mts';
import type { Checker, Finding, Located } from '../problem-types.mts';
import { nameOf } from './import-bindings.mts';
import { importOf, isFromPackage, resolvedExpression } from './ts-nodes.mts';

export type ParseOperands = {
  readonly schema: TypeScript.Node | undefined;
  readonly input: TypeScript.Expression | undefined;
};
type Text = { readonly source: string; readonly name?: string | undefined };

const MAX_SOURCE_DEPTH = 6;
const ENVIRONMENT = 'environment';
const SEARCH_PARAMS = 'URL search parameters';
const PROCESS_MODULES = new Set<string | undefined>(['process', 'node:process']);
const ENV_OWNERS = new Set(['process', 'Bun']);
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

function isProcessEnv(node: Access): boolean {
  if (accessedName(node) !== 'env') {
    return false;
  }
  const owner = node.expression;
  return ts.isMetaProperty(owner) || (ts.isIdentifier(owner) && ENV_OWNERS.has(owner.text));
}

function identifierText(
  node: TypeScript.Identifier,
  checker: Checker,
  depth: number,
): Text | undefined {
  if (node.text === 'searchParams') {
    return { source: SEARCH_PARAMS };
  }
  const binding = importOf(node);
  if (binding !== undefined) {
    return PROCESS_MODULES.has(binding.source) && binding.imported === 'env'
      ? { source: ENVIRONMENT }
      : undefined;
  }
  return textOf(resolvedExpression(node, checker), checker, depth + 1);
}

function memberText(node: Access, checker: Checker, depth: number): Text | undefined {
  if (isProcessEnv(node)) {
    return { source: ENVIRONMENT };
  }
  const name = accessedName(node);
  if (name === 'searchParams') {
    return { source: SEARCH_PARAMS };
  }
  const owner = textOf(node.expression, checker, depth + 1);
  return owner?.source === ENVIRONMENT ? { source: ENVIRONMENT, name } : undefined;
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
    return textOf(first, checker, depth + 1);
  }
  const params = textOf(owner, checker, depth + 1);
  if (params?.source !== SEARCH_PARAMS) {
    return undefined;
  }
  if (method === 'get') {
    const name = first !== undefined && ts.isStringLiteralLike(first) ? first.text : undefined;
    return { source: SEARCH_PARAMS, name };
  }
  return method === 'entries' ? params : undefined;
}

function entryValue(entry: TypeScript.ObjectLiteralElementLike): TypeScript.Node | undefined {
  if (ts.isSpreadAssignment(entry)) {
    return entry.expression;
  }
  if (ts.isPropertyAssignment(entry)) {
    return entry.initializer;
  }
  return ts.isShorthandPropertyAssignment(entry) ? entry.name : undefined;
}

function literalText(
  literal: TypeScript.ObjectLiteralExpression,
  checker: Checker,
  depth: number,
): Text | undefined {
  const found = literal.properties.map((entry) => textOf(entryValue(entry), checker, depth + 1));
  const [first] = found;
  return first !== undefined && found.every((each) => each !== undefined)
    ? { source: first.source }
    : undefined;
}

function wrappedExpression(node: TypeScript.Node): TypeScript.Expression | undefined {
  if (ts.isBinaryExpression(node)) {
    const operator = node.operatorToken.kind;
    return operator === ts.SyntaxKind.QuestionQuestionToken ||
      operator === ts.SyntaxKind.BarBarToken
      ? node.left
      : undefined;
  }
  return ts.isParenthesizedExpression(node) ||
    ts.isAsExpression(node) ||
    ts.isSatisfiesExpression(node) ||
    ts.isNonNullExpression(node)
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
      ? { source: SEARCH_PARAMS }
      : undefined;
  }
  return textOf(wrappedExpression(node), checker, depth + 1);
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
  if (!ts.isPropertyAssignment(section) || !ENV_SECTIONS.has(nameOf(section.name))) {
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
  if (found === undefined) {
    return [];
  }
  const fields = schemaProblems(schema, checker);
  const findings = fields ?? (found.name === undefined ? [] : leaf(found.name, schema, checker));
  return casts(findings, found.source, call);
}
