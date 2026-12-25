import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import {
  isFunctionNode,
  referencesOf,
  stringValue,
} from '../../../analysis/constant-resolution.mts';
import { matches } from '../../../lifecycles/shared/scopes.mts';
import {
  callName,
  memberName,
  staticKey,
  unwrapped,
  type Context,
} from '../../../security/security-values.mts';
import { soleReturnedValue } from '../../../typed/syntax-views.mts';
import { nextStep } from '../../query-chains.mts';
import { outerOf } from '../../result-uses.mts';

type MaybeNode = TSESTree.Node | undefined;

const PLACEHOLDER = /^(?:\?|\$)(?:::\w+(?:\[\])?)?$/u;
const OPENS_IN = /\bin\s*\(\s*$/iu;
const CLOSES = /^\s*\)/u;
const CONDITIONS = new Set<string | undefined>(['where', 'andWhere', 'orWhere']);
const SPREAD_NAME = /:\.\.\.(\w+)/gu;

function quasiText(quasi: TSESTree.TemplateElement | undefined): string {
  return String(quasi?.value.cooked);
}

function fixedText(node: MaybeNode): string | undefined {
  const target = unwrapped(node ?? undefined);
  if (target?.type === AST_NODE_TYPES.TemplateLiteral) {
    return target.quasis.map(quasiText).join('');
  }
  if (target?.type === AST_NODE_TYPES.BinaryExpression && target.operator === '+') {
    return stringValue(unwrapped(target.left));
  }
  return stringValue(target);
}

function endText(node: TSESTree.Node): string | undefined {
  const target = unwrapped(node);
  if (target.type === AST_NODE_TYPES.TemplateLiteral) {
    return quasiText(target.quasis.at(-1));
  }
  return stringValue(
    target.type === AST_NODE_TYPES.BinaryExpression ? unwrapped(target.right) : target,
  );
}

function endsSum(parent: TSESTree.BinaryExpression, site: TSESTree.Node): boolean {
  return (
    parent.operator === '+' && parent.right === site && matches(OPENS_IN, endText(parent.left))
  );
}

function fillsTemplate(parent: TSESTree.TemplateLiteral, site: TSESTree.Node): boolean {
  const index = parent.expressions.findIndex((expression) => expression === site);
  return (
    OPENS_IN.test(quasiText(parent.quasis[index])) &&
    CLOSES.test(quasiText(parent.quasis[index + 1]))
  );
}

function standsInList(node: TSESTree.Node): boolean {
  const site = outerOf(node);
  const { parent } = site;
  if (parent?.type === AST_NODE_TYPES.BinaryExpression) {
    return endsSum(parent, site);
  }
  return parent?.type === AST_NODE_TYPES.TemplateLiteral && fillsTemplate(parent, site);
}

function placesOf(context: Context, joined: TSESTree.Node): readonly TSESTree.Node[] {
  const site = outerOf(joined);
  const declarator = site.parent;
  if (
    declarator?.type !== AST_NODE_TYPES.VariableDeclarator ||
    declarator.id.type !== AST_NODE_TYPES.Identifier
  ) {
    return [site];
  }
  const { id } = declarator;
  return referencesOf(context, id, id.name).map(({ identifier }) => identifier);
}

function returnsPlaceholder(callback: MaybeNode): boolean {
  return isFunctionNode(callback) && matches(PLACEHOLDER, fixedText(soleReturnedValue(callback)));
}

/** The list whose elements `call` turns into the placeholders of an `IN (...)` in a query text. */
export function placeholderList(context: Context, call: TSESTree.CallExpression): MaybeNode {
  const callee = unwrapped(call.callee);
  const [callback] = call.arguments;
  if (
    callee.type !== AST_NODE_TYPES.MemberExpression ||
    memberName(callee) !== 'map' ||
    !returnsPlaceholder(callback)
  ) {
    return undefined;
  }
  const joined = nextStep(call);
  const isJoined = joined !== undefined && callName(joined) === 'join';
  return isJoined && placesOf(context, joined).some(standsInList) ? callee.object : undefined;
}

/** The lists that TypeORM writes out for the `:...name` parameters of one condition. */
export function namedLists(call: TSESTree.CallExpression): TSESTree.Node[] {
  const callee = unwrapped(call.callee);
  const [condition, parameters] = call.arguments;
  const text = fixedText(condition);
  const values = unwrapped(parameters);
  if (
    callee.type !== AST_NODE_TYPES.MemberExpression ||
    !CONDITIONS.has(memberName(callee)) ||
    text === undefined ||
    values?.type !== AST_NODE_TYPES.ObjectExpression
  ) {
    return [];
  }
  const names = new Set([...text.matchAll(SPREAD_NAME)].map(([, name]) => name));
  return values.properties.flatMap((property) =>
    property.type === AST_NODE_TYPES.Property && names.has(staticKey(property))
      ? [property.value]
      : [],
  );
}
