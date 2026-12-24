import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import type TypeScript from 'typescript';
import {
  resultEntity,
  type JoinSite,
  type Types,
} from '../../../rules/joins/relations/relation-types.mts';
import {
  topLevelIncludes,
  type TopInclude,
} from '../../../rules/joins/relations/sequelize-includes.mts';
import {
  memberName,
  typeServices,
  type Context,
} from '../../../rules/security/security-values.mts';
import { allOf } from '../../edits/plans.mts';
import { addingProperty, isPlainObject, keyName, valueOf } from '../../support/objects.mts';
import { projectMentions } from '../../support/project/program.mts';
import { replacing, type FixPlan } from '../../support/ranges.mts';
import { avoidsRelations, hasOnlyKeys } from './option-types.mts';
import { isHasMany } from './sequelize-associations.mts';

const WHERE = 'where';
const KEYS = new Set(['include', WHERE, 'limit', 'offset', 'distinct', 'order']);
const ENTRY_KEYS = new Set(['model', 'as', 'association']);
const HOOKS = ['beforeFind', 'BeforeFind', 'addHook(', 'afterFind', 'AfterFind', 'defaultScope'];
const COLUMN_PATH = /[.$]/u;

function isColumn(item: TSESTree.Node | undefined): boolean {
  return (
    item?.type === AST_NODE_TYPES.Literal &&
    typeof item.value === 'string' &&
    !COLUMN_PATH.test(item.value)
  );
}

function isColumnEntry(item: TSESTree.Node | undefined): boolean {
  return (
    isColumn(item) ||
    (item?.type === AST_NODE_TYPES.ArrayExpression &&
      item.elements.every((each) => isColumn(each ?? undefined)))
  );
}

function isColumnOrder(node: TSESTree.Node | undefined): boolean {
  return (
    node === undefined ||
    (node.type === AST_NODE_TYPES.ArrayExpression &&
      node.elements.every((item) => isColumnEntry(item ?? undefined)))
  );
}

function isPlainWhere(node: TSESTree.Node | undefined): boolean {
  return (
    node === undefined ||
    (isPlainObject(node) &&
      node.properties.every((property) => !COLUMN_PATH.test(String(keyName(property)))))
  );
}

function ownerName(types: Types, call: TSESTree.CallExpression): string | undefined {
  const entity = resultEntity(types, call);
  return (entity?.aliasSymbol ?? entity?.getSymbol())?.getName();
}

function entryPlan(context: Context, include: TopInclude): FixPlan | undefined {
  const { entry } = include;
  const text = context.sourceCode.getText(entry);
  if (entry.type === AST_NODE_TYPES.Literal) {
    return replacing(entry.range, `{ association: ${text}, separate: true }`);
  }
  if (entry.type === AST_NODE_TYPES.Identifier || entry.type === AST_NODE_TYPES.MemberExpression) {
    return replacing(entry.range, `{ model: ${text}, separate: true }`);
  }
  return entry.type === AST_NODE_TYPES.ObjectExpression && hasOnlyKeys(entry, ENTRY_KEYS)
    ? addingProperty(context.sourceCode, entry, 'separate: true')
    : undefined;
}

function separated(
  program: TypeScript.Program,
  { owner, joined }: { readonly owner: string; readonly joined: ReadonlyMap<string, boolean> },
  includes: readonly TopInclude[],
): TopInclude[] | undefined {
  const names = [...joined.keys()];
  const many = [...joined].filter(([, isMany]) => isMany).map(([name]) => name);
  const byName = new Map<string, TopInclude>();
  for (const each of includes) {
    if (!byName.has(each.name)) {
      byName.set(each.name, each);
    }
  }
  const chosen = many.slice(1).map((name) => byName.get(name));
  const proven = chosen.every(
    (each) => each?.many === true && isHasMany(program, { owner, name: each.name }),
  );
  return !proven || names.some((name) => name.includes('.'))
    ? undefined
    : chosen.filter((each) => each !== undefined);
}

function isPlainQuery(options: TSESTree.ObjectExpression): boolean {
  return (
    hasOnlyKeys(options, KEYS) &&
    isPlainWhere(valueOf(options, WHERE)) &&
    avoidsRelations(valueOf(options, WHERE), new Set()) &&
    isColumnOrder(valueOf(options, 'order'))
  );
}

function countsDistinct(
  { callee }: TSESTree.CallExpression,
  options: TSESTree.ObjectExpression,
): boolean {
  if (callee.type !== AST_NODE_TYPES.MemberExpression || memberName(callee) !== 'findAndCountAll') {
    return true;
  }
  const distinct = valueOf(options, 'distinct');
  return distinct?.type === AST_NODE_TYPES.Literal && distinct.value === true;
}

function includeArray(
  context: Context,
  call: TSESTree.CallExpression,
  options: TSESTree.ObjectExpression,
): TSESTree.ArrayExpression | undefined {
  const include = valueOf(options, 'include');
  const fits =
    call.arguments.includes(options) &&
    include?.type === AST_NODE_TYPES.ArrayExpression &&
    isPlainQuery(options) &&
    countsDistinct(call, options) &&
    !projectMentions(context, HOOKS);
  return fits ? include : undefined;
}

export function sequelizeSeparateFix(
  context: Context,
  types: Types,
  { join, call }: { readonly join: JoinSite; readonly call: TSESTree.CallExpression },
): ReturnType<typeof allOf> {
  const { node: options } = join;
  if (options.type !== AST_NODE_TYPES.ObjectExpression) {
    return undefined;
  }
  const owner = ownerName(types, call);
  const program = typeServices(context)?.program;
  const include = includeArray(context, call, options);
  if (owner === undefined || program === undefined || include === undefined) {
    return undefined;
  }
  const includes = topLevelIncludes(context, types, { call, options });
  const direct = includes.filter((each) => each.entry.parent === include);
  const chosen =
    direct.length === includes.length
      ? separated(program, { owner, joined: join.joined }, direct)
      : undefined;
  return chosen === undefined ? undefined : allOf(chosen.map((each) => entryPlan(context, each)));
}
