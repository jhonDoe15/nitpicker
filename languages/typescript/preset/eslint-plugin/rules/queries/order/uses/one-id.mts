import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { appendAll } from '../../../../../../../../shared/lists/lists.mts';
import {
  isFunctionNode,
  resolveConstant,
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
import type { Step } from '../../query-chains.mts';
import { queriedLabel, tableLabel } from './table-names.mts';

type MaybeNode = TSESTree.Node | undefined;
type Column = { readonly owner: string | undefined; readonly name: string | undefined };
type Tables = {
  readonly context: Context;
  readonly wanted: string | undefined;
  readonly known: readonly (string | undefined)[];
};
type Chain = { readonly steps: readonly Step[]; readonly root: TSESTree.Node | undefined };

const WHERE_STEPS = new Set<string | undefined>(['where', 'andWhere']);
const COLUMN_CALLS = new Set<string | undefined>(['ref', 'col', 'column', 'raw']);
const LIST_OPERATORS = new Set<string | undefined>([
  'Any',
  'ArrayOverlap',
  'Between',
  'ILike',
  'In',
  'IsNull',
  'LessThan',
  'LessThanOrEqual',
  'Like',
  'MoreThan',
  'MoreThanOrEqual',
  'Not',
  'Or',
  'Raw',
]);
const EQUAL_KEYS = new Set<string | undefined>(['equals', '$eq', 'eq']);
const COMPARISON_SIZE = 3;
const EQUAL_SIGN = /^={1,2}$/u;
const COLUMN_TEXT = /^(?:(?<owner>[\w.]+)\.)?(?<name>\w+)$/u;
const ID_TEXT = /^\s*(?:(?<owner>\w+)\.)?id\s*=\s*(?::\w+|\?|\$\d+|'[^']*'|\d+)\s*$/u;
const OR_TEXT = /\b(?:or|OR)\b/u;
const AND_TEXT = /\b(?:and|AND)\b/u;
const JOIN_STEP = /join/iu;
const ALTERNATIVE_STEP = /^(?:or(?!der)|union|intersect|except)/u;

function columnOf(context: Context, node: MaybeNode): Column | undefined {
  const target = unwrapped(node);
  const text = stringValue(target);
  if (text !== undefined) {
    const found = COLUMN_TEXT.exec(text)?.groups;
    return found && { owner: found['owner'], name: found['name'] };
  }
  return target?.type === AST_NODE_TYPES.MemberExpression
    ? { owner: context.sourceCode.getText(unwrapped(target.object)), name: memberName(target) }
    : undefined;
}

function isOwnedBy(owner: string | undefined, wanted: string | undefined): boolean {
  return owner === undefined || wanted === undefined || owner === wanted;
}

function isId({ context, wanted }: Tables, node: MaybeNode): boolean {
  const column = columnOf(context, node);
  return column?.name === 'id' && isOwnedBy(column.owner, wanted);
}

function isValue({ context, known }: Tables, node: MaybeNode): boolean {
  const target = unwrapped(node);
  if (target === undefined || target.type === AST_NODE_TYPES.ArrayExpression) {
    return false;
  }
  if (target.type === AST_NODE_TYPES.CallExpression) {
    const name = callName(target);
    return !(COLUMN_CALLS.has(name) || LIST_OPERATORS.has(name));
  }
  return !(
    target.type === AST_NODE_TYPES.MemberExpression &&
    known.includes(context.sourceCode.getText(unwrapped(target.object)))
  );
}

function isIdEquality(tables: Tables, [left, right]: readonly TSESTree.Node[]): boolean {
  return (
    (isId(tables, left) && isValue(tables, right)) || (isId(tables, right) && isValue(tables, left))
  );
}

function isIdText({ wanted }: Tables, text: string): boolean {
  return (
    !OR_TEXT.test(text) &&
    text.split(AND_TEXT).some((part) => {
      const found = ID_TEXT.exec(part);
      return found !== null && isOwnedBy(found.groups?.['owner'], wanted);
    })
  );
}

function isIdComparison(tables: Tables, args: readonly TSESTree.Node[]): boolean {
  const [column, operator, value] = args;
  return (
    args.length === COMPARISON_SIZE &&
    matches(EQUAL_SIGN, stringValue(unwrapped(operator))) &&
    isId(tables, column) &&
    isValue(tables, value)
  );
}

function isIdValue(tables: Tables, value: TSESTree.Node): boolean {
  const target = unwrapped(value);
  if (target.type !== AST_NODE_TYPES.ObjectExpression) {
    return isValue(tables, target);
  }
  const [only, ...others] = target.properties;
  return (
    others.length === 0 &&
    only?.type === AST_NODE_TYPES.Property &&
    EQUAL_KEYS.has(staticKey(only)) &&
    isValue(tables, only.value)
  );
}

function listed(node: TSESTree.Node): TSESTree.Node[] {
  const target = unwrapped(node);
  return target.type === AST_NODE_TYPES.ArrayExpression
    ? target.elements.filter((element) => element !== null)
    : [target];
}

function objectParts(tables: Tables, object: TSESTree.ObjectExpression): true | TSESTree.Node[] {
  const spread = object.properties.findLastIndex(
    (property) => property.type === AST_NODE_TYPES.SpreadElement,
  );
  const parts: TSESTree.Node[] = [];
  const properties = object.properties
    .slice(spread + 1)
    .filter((property) => property.type === AST_NODE_TYPES.Property);
  for (const property of properties) {
    const key = staticKey(property);
    if ((key === 'id' || isId(tables, property.key)) && isIdValue(tables, property.value)) {
      return true;
    }
    appendAll(parts, key === 'AND' ? listed(property.value) : []);
  }
  return parts;
}

function callParts(tables: Tables, call: TSESTree.CallExpression): true | TSESTree.Node[] {
  const name = callName(call);
  if (name === 'and') {
    return call.arguments.flatMap(listed);
  }
  const equal = name === 'eq' && isIdEquality(tables, call.arguments);
  return equal || isIdComparison(tables, call.arguments) ? true : [];
}

function conditionParts(tables: Tables, node: TSESTree.Node): true | TSESTree.Node[] {
  if (node.type === AST_NODE_TYPES.SpreadElement) {
    return listed(resolveConstant(tables.context, node.argument));
  }
  const target = unwrapped(resolveConstant(tables.context, node));
  const text = stringValue(target);
  if (text !== undefined) {
    return isIdText(tables, text) ? true : [];
  }
  if (isFunctionNode(target)) {
    const returned = soleReturnedValue(target);
    return returned === undefined ? [] : [returned];
  }
  if (target.type === AST_NODE_TYPES.ObjectExpression) {
    return objectParts(tables, target);
  }
  return target.type === AST_NODE_TYPES.CallExpression ? callParts(tables, target) : [];
}

function fixesId(tables: Tables, condition: MaybeNode): boolean {
  const pending = condition === undefined ? [] : [condition];
  for (const node of pending) {
    const parts = conditionParts(tables, node);
    if (parts === true) {
      return true;
    }
    appendAll(
      pending,
      parts.filter((part) => !pending.includes(part)),
    );
  }
  return false;
}

function whereFixesId(tables: Tables, { call }: Step): boolean {
  const [column, value] = call.arguments;
  const isPair = call.arguments.length === 2 && columnOf(tables.context, column) !== undefined;
  if (isPair) {
    return isId(tables, column) && isValue(tables, value);
  }
  return isIdComparison(tables, call.arguments) || fixesId(tables, column);
}

function joinsOneRow(context: Context, { call }: Step): boolean {
  const [table, ...conditions] = call.arguments;
  const wanted = tableLabel(context, table);
  const tables: Tables = { context, wanted, known: [] };
  return (
    wanted !== undefined &&
    conditions.some((condition) => {
      const column = columnOf(context, condition);
      return column === undefined
        ? fixesId(tables, condition)
        : column.name === 'id' && column.owner === wanted;
    })
  );
}

export function chainFixesId(context: Context, { steps, root }: Chain): boolean {
  const joins = steps.filter(({ name }) => matches(JOIN_STEP, name));
  const wanted = queriedLabel(context, steps, root);
  const known = [wanted, ...joins.map(({ call }) => tableLabel(context, call.arguments[0]))];
  const takesEntities = steps.some(({ name }) => name === 'take');
  return (
    !steps.some(({ name }) => matches(ALTERNATIVE_STEP, name)) &&
    (takesEntities || joins.every((join) => joinsOneRow(context, join))) &&
    steps.some(
      (step) => WHERE_STEPS.has(step.name) && whereFixesId({ context, wanted, known }, step),
    )
  );
}

export function optionsFixId(context: Context, where: MaybeNode): boolean {
  return fixesId({ context, wanted: undefined, known: [] }, where);
}
