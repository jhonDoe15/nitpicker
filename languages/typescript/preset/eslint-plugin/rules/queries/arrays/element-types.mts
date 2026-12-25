import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { appendAll } from '../../../../../../../shared/lists/lists.mts';
import { EMPTY_TYPES, stageOf, type Route } from '../../analysis/imported/declared-types.mts';
import { ELEMENT, isConstAssertion } from '../../analysis/imported/member-steps.mts';
import { declarationAt, type Place } from '../../analysis/imported/source-modules.mts';
import { unwrapped, type Context } from '../../security/security-values.mts';
import { sameValuesSource } from './same-size.mts';
import { constInit } from './sources/chunks.mts';

const MAX_ROUTES = 50;
const MAX_SOURCES = 6;
const CHOICES = new Set<string>([
  AST_NODE_TYPES.TSBooleanKeyword,
  AST_NODE_TYPES.TSEnumDeclaration,
  AST_NODE_TYPES.TSLiteralType,
  ...EMPTY_TYPES,
]);

function isKeyOfValue({ node }: Route): boolean {
  return (
    node.type === AST_NODE_TYPES.TSTypeOperator &&
    node.operator === 'keyof' &&
    node.typeAnnotation?.type === AST_NODE_TYPES.TSTypeQuery
  );
}

function variableOfType(
  module: Route['module'],
  type: TSESTree.TypeNode,
): TSESTree.VariableDeclarator | undefined {
  const declared =
    type.type === AST_NODE_TYPES.TSTypeQuery
      ? declarationAt(module, type.exprName)?.definition.node
      : undefined;
  return declared?.type === AST_NODE_TYPES.VariableDeclarator ? declared : undefined;
}

function isItemOfConstant({ module, node }: Route): boolean {
  if (node.type !== AST_NODE_TYPES.TSIndexedAccessType) {
    return false;
  }
  const init = variableOfType(module, node.objectType)?.init;
  return init?.type === AST_NODE_TYPES.TSAsExpression && isConstAssertion(init);
}

function nextRoutes(route: Route): readonly Route[] {
  if (route.steps.length === 0 && route.node.type === AST_NODE_TYPES.TSUnionType) {
    return route.node.types.map((node) => ({ ...route, node }));
  }
  const stage = stageOf(route);
  return 'next' in stage && stage.next !== undefined ? [stage.next] : [];
}

function isChoice(route: Route): boolean {
  const { node, steps } = route;
  return (
    steps.length === 0 && (CHOICES.has(node.type) || isKeyOfValue(route) || isItemOfConstant(route))
  );
}

function hasChoiceItems({ module, node }: Place): boolean {
  const routes: Route[] = [{ module, node, steps: [ELEMENT] }];
  for (const route of routes) {
    if (isChoice(route)) {
      continue;
    }
    const next = nextRoutes(route);
    if (next.length === 0 || routes.length > MAX_ROUTES) {
      return false;
    }
    appendAll(routes, next);
  }
  return true;
}

/** Whether the items of the list have an enum or a union of literals as their type, so few values differ. */
export function isListOfChoices(context: Context, list: TSESTree.Node): boolean {
  const sources = [unwrapped(list)];
  for (const node of sources) {
    if (hasChoiceItems({ module: context, node })) {
      return true;
    }
    const next =
      node.type === AST_NODE_TYPES.Identifier ? constInit(context, node) : sameValuesSource(node);
    if (next !== undefined && sources.length < MAX_SOURCES) {
      sources.push(next);
    }
  }
  return false;
}
