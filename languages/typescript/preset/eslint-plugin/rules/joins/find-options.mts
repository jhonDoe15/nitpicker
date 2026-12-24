import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import path from 'node:path';
import { stringValue } from '../analysis/constant-resolution.mts';
import { configuredStrategy, findJoinsByDefault } from './load-strategy.mts';
import {
  memberName,
  propertyNamed,
  resolvedValue,
  staticKey,
  type Context,
} from '../security/security-values.mts';
import {
  declaringFile,
  joinPaths,
  resultEntity,
  type JoinSite,
  type Types,
} from './relations/relation-types.mts';
import { appendAll } from '../../../../../../shared/lists/lists.mts';

type MaybeNode = TSESTree.Node | undefined;
type PathEntry = { readonly path: readonly string[]; readonly value: MaybeNode };

const TYPEORM_FINDS = new Set(['find', 'findOne', 'findOneOrFail', 'findAndCount']);
const MIKRO_ORM_FINDS = new Set(['find', 'findOne', 'findOneOrFail', 'findAll', 'findAndCount']);
const MIKRO_ORM_WILDCARDS = new Set(['*', '$infer']);
const JOINED = 'joined';

function calledName(call: TSESTree.CallExpression): string | undefined {
  return call.callee.type === AST_NODE_TYPES.MemberExpression ? memberName(call.callee) : undefined;
}

function optionsWith(
  context: Context,
  call: TSESTree.CallExpression,
  name: string,
): TSESTree.Node | undefined {
  return call.arguments
    .map((argument) => resolvedValue(context, argument))
    .findLast(
      (argument) =>
        argument?.type === AST_NODE_TYPES.ObjectExpression &&
        propertyNamed(context, argument, name) !== undefined,
    );
}

function objectEntries(
  context: Context,
  object: TSESTree.ObjectExpression,
  prefix: readonly string[],
): PathEntry[] {
  return object.properties.flatMap((property) => {
    if (property.type !== AST_NODE_TYPES.Property) {
      return [];
    }
    const key = staticKey(property);
    const value = resolvedValue(context, property.value);
    if (key === undefined || (value?.type === AST_NODE_TYPES.Literal && value.value !== true)) {
      return [];
    }
    return [{ path: [...prefix, key], value }];
  });
}

function objectPaths(context: Context, object: TSESTree.ObjectExpression): (readonly string[])[] {
  const pending = objectEntries(context, object, []);
  for (const { path, value } of pending) {
    if (value?.type === AST_NODE_TYPES.ObjectExpression) {
      appendAll(pending, objectEntries(context, value, path));
    }
  }
  return pending.map(({ path }) => path);
}

function listedPaths(context: Context, value: MaybeNode): string[][] {
  const list = resolvedValue(context, value);
  if (list?.type === AST_NODE_TYPES.ObjectExpression) {
    return objectPaths(context, list).map((entry) => [...entry]);
  }
  const entries: readonly MaybeNode[] =
    list?.type === AST_NODE_TYPES.ArrayExpression
      ? list.elements.map((element) => element ?? undefined)
      : [list];
  return entries.flatMap((entry) => {
    const text = stringValue(resolvedValue(context, entry));
    if (text === undefined || MIKRO_ORM_WILDCARDS.has(text)) {
      return [];
    }
    const [head = ''] = text.split(':');
    return [head.split('.')];
  });
}

function isQueryStrategy(context: Context, options: MaybeNode): boolean {
  return (
    stringValue(resolvedValue(context, propertyNamed(context, options, 'relationLoadStrategy'))) ===
    'query'
  );
}

function ownStrategyJoins(context: Context, given: TSESTree.Node): boolean {
  const strategy = resolvedValue(context, given);
  return strategy?.type === AST_NODE_TYPES.MemberExpression
    ? memberName(strategy) === 'JOINED'
    : stringValue(strategy) === JOINED;
}

function isUndefined(node: TSESTree.Node): boolean {
  return node.type === AST_NODE_TYPES.Identifier && node.name === 'undefined';
}

function mikroOrmJoins(context: Context, options: MaybeNode, declaredIn: string): boolean {
  const given = propertyNamed(context, options, 'strategy');
  const directory = path.dirname(context.filename);
  return given === undefined || isUndefined(given)
    ? findJoinsByDefault(directory, declaredIn)
    : ownStrategyJoins(context, given) && configuredStrategy(directory) !== 'never-joined';
}

type OrmShape = {
  readonly orm: JoinSite['orm'];
  readonly option: string;
  readonly packageName: string;
  readonly joins: (context: Context, options: MaybeNode, declaredIn: string) => boolean;
};

const TYPEORM: OrmShape = {
  orm: 'typeorm',
  option: 'relations',
  packageName: 'typeorm',
  joins: (context, options) => !isQueryStrategy(context, options),
};

const MIKRO_ORM: OrmShape = {
  orm: 'mikroOrm',
  option: 'populate',
  packageName: '@mikro-orm',
  joins: mikroOrmJoins,
};

function ormJoins(
  { context, types }: { readonly context: Context; readonly types: Types },
  call: TSESTree.CallExpression,
  { orm, option, packageName, joins }: OrmShape,
): JoinSite | undefined {
  const options = optionsWith(context, call, option);
  if (options === undefined) {
    return undefined;
  }
  const file = declaringFile(types, call, [packageName]);
  if (file === undefined || !joins(context, options, file)) {
    return undefined;
  }
  const paths = listedPaths(context, propertyNamed(context, options, option));
  return { orm, node: options, joined: joinPaths(types, resultEntity(types, call), paths) };
}

export function findJoins(
  context: Context,
  types: Types,
  call: TSESTree.CallExpression,
): JoinSite | undefined {
  const name = calledName(call);
  return (
    (name !== undefined && TYPEORM_FINDS.has(name)
      ? ormJoins({ context, types }, call, TYPEORM)
      : undefined) ??
    (name !== undefined && MIKRO_ORM_FINDS.has(name)
      ? ormJoins({ context, types }, call, MIKRO_ORM)
      : undefined)
  );
}
