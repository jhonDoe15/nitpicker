import { AST_NODE_TYPES, type TSESLint, type TSESTree } from '@typescript-eslint/utils';
import { MIKRO_ORM, TYPEORM } from '../../rules/persistence/orm-bindings.mts';
import type { SourceCode } from '../../rules/typed/node-views.mts';
import { importingName } from '../edits/imports.mts';
import { allOf, type FixPlans } from '../edits/plans.mts';
import { appendingArgument } from '../support/calls.mts';
import { addingProperty, isPlainObject, keyName } from '../support/objects.mts';
import { inserting, type FixPlan } from '../support/ranges.mts';
import { isImportedName } from '../support/scope.mts';
import { hasMigrationSignal } from './migration-signals.mts';

export type IndexTarget = {
  readonly node: TSESTree.CallExpression;
  readonly orm: string;
};
type Member = TSESTree.PropertyDefinition;

const OPTION = 'index: true';
const TYPEORM_SOURCE = 'typeorm';
const INDEX = 'Index';
const BLOCKING_OPTIONS = new Set(['index', 'unique', 'persist']);

function memberOf(call: TSESTree.CallExpression): Member | undefined {
  const decorator = call.parent;
  const member = decorator.parent;
  return decorator.type === AST_NODE_TYPES.Decorator &&
    member?.type === AST_NODE_TYPES.PropertyDefinition
    ? member
    : undefined;
}

function isAbstractOwner(member: Member): boolean {
  const owner = member.parent.parent;
  return owner.type === AST_NODE_TYPES.ClassDeclaration && owner.abstract;
}

function isImported(sourceCode: SourceCode, identifier: TSESTree.Node): boolean {
  return (
    identifier.type === AST_NODE_TYPES.Identifier &&
    isImportedName(sourceCode, identifier, identifier.name)
  );
}

function indexing(sourceCode: SourceCode, member: Member, callee: string): FixPlan {
  const start = member.range[0];
  const lineStart = sourceCode.text.lastIndexOf('\n', start - 1) + 1;
  const before = sourceCode.text.slice(lineStart, start);
  const text = /^\s*$/u.test(before) ? `@${callee}()\n${before}` : `@${callee}() `;
  return inserting(start, text);
}

function namespaceFix(
  sourceCode: SourceCode,
  member: Member,
  object: TSESTree.Expression,
): FixPlans | undefined {
  return isImported(sourceCode, object) && object.type === AST_NODE_TYPES.Identifier
    ? allOf([indexing(sourceCode, member, `${object.name}.${INDEX}`)])
    : undefined;
}

function typeormFix(
  sourceCode: SourceCode,
  node: TSESTree.CallExpression,
  member: Member,
): FixPlans | undefined {
  const { callee } = node;
  if (callee.type === AST_NODE_TYPES.MemberExpression) {
    return namespaceFix(sourceCode, member, callee.object);
  }
  if (!isImported(sourceCode, callee)) {
    return undefined;
  }
  const edit = importingName(sourceCode, sourceCode.ast, {
    sources: [TYPEORM_SOURCE],
    name: INDEX,
    sites: [member],
  });
  if (edit === undefined) {
    return undefined;
  }
  const decorated = indexing(sourceCode, member, INDEX);
  return allOf(edit.present ? [decorated] : [decorated, edit.plan]);
}

function takesAddedOptions(
  first: TSESTree.CallExpressionArgument,
  second: TSESTree.CallExpressionArgument | undefined,
): boolean {
  return (
    second === undefined &&
    (first.type === AST_NODE_TYPES.ArrowFunctionExpression || first.type === AST_NODE_TYPES.Literal)
  );
}

function optionsFix(sourceCode: SourceCode, call: TSESTree.CallExpression): FixPlan | undefined {
  const [first, second, ...rest] = call.arguments;
  if (rest.length > 0) {
    return undefined;
  }
  if (first === undefined) {
    return appendingArgument(sourceCode, call, `{ ${OPTION} }`);
  }
  const target = second ?? first;
  if (isPlainObject(target)) {
    const blocked = target.properties.some((property) =>
      BLOCKING_OPTIONS.has(String(keyName(property))),
    );
    return blocked ? undefined : addingProperty(sourceCode, target, OPTION);
  }
  return takesAddedOptions(first, second)
    ? appendingArgument(sourceCode, call, `{ ${OPTION} }`)
    : undefined;
}

export function indexFix(
  sourceCode: SourceCode,
  filename: string,
  target: IndexTarget,
): TSESLint.ReportFixFunction | undefined {
  const member = memberOf(target.node);
  if (
    member === undefined ||
    isAbstractOwner(member) ||
    hasMigrationSignal(filename, sourceCode.text)
  ) {
    return undefined;
  }
  if (target.orm === TYPEORM) {
    return typeormFix(sourceCode, target.node, member);
  }
  if (target.orm !== MIKRO_ORM) {
    return undefined;
  }
  const plan = optionsFix(sourceCode, target.node);
  return plan === undefined ? undefined : allOf([plan]);
}
