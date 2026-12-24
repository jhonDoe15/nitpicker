import { AST_NODE_TYPES } from '@typescript-eslint/utils';
import type { TSESTree } from '@typescript-eslint/utils';
import { wordsOf as untypedWordsOf } from '../../../../../../../shared/naming/secret-words.mts';
import { isClientName, stepIn } from './builders.mts';
import type { CallChain, ChainStep, OrmKind, OrmSite } from './chains.mts';
import { tableKey } from './table-names.mts';

const wordsOf: (name: string) => string[] = untypedWordsOf;

const PRISMA = 'prisma';
const SEQUELIZE = 'sequelize';
const UPSERT = 'upsert';
const UPDATE = 'update';
const FIND_ONE = 'findOne';
const PENULTIMATE = -2;
const ANTEPENULTIMATE = -3;
const PRISMA_MIN_STEPS = 3;

type ModelOrm = typeof PRISMA | 'typeorm' | 'mikro' | typeof SEQUELIZE;

const REPOSITORY_ORMS: readonly ModelOrm[] = ['typeorm', 'mikro'];
const METHODS: Readonly<Record<ModelOrm, Readonly<Record<OrmKind, ReadonlySet<string>>>>> = {
  prisma: {
    write: new Set([
      'create',
      'createMany',
      'createManyAndReturn',
      UPDATE,
      'updateMany',
      'updateManyAndReturn',
      UPSERT,
      'delete',
      'deleteMany',
    ]),
    read: new Set([
      'findUnique',
      'findFirst',
      'findMany',
      'findUniqueOrThrow',
      'findFirstOrThrow',
      'count',
    ]),
  },
  typeorm: {
    write: new Set([
      'save',
      'insert',
      UPDATE,
      UPSERT,
      'delete',
      'remove',
      'softDelete',
      'softRemove',
      'restore',
      'recover',
      'increment',
      'decrement',
    ]),
    read: new Set([
      'find',
      'findBy',
      FIND_ONE,
      'findOneBy',
      'findOneOrFail',
      'findOneByOrFail',
      'findAndCount',
      'count',
      'countBy',
      'exist',
      'exists',
      'existsBy',
    ]),
  },
  mikro: {
    write: new Set([
      'persistAndFlush',
      'removeAndFlush',
      'nativeInsert',
      'nativeUpdate',
      'nativeDelete',
      UPSERT,
      'upsertMany',
      'insert',
      'insertMany',
    ]),
    read: new Set(['find', FIND_ONE, 'findOneOrFail', 'findAndCount', 'count']),
  },
  sequelize: {
    write: new Set([
      'create',
      'bulkCreate',
      UPDATE,
      'destroy',
      UPSERT,
      'increment',
      'decrement',
      'restore',
      'findOrCreate',
    ]),
    read: new Set([FIND_ONE, 'findAll', 'findByPk', 'findAndCountAll', 'count']),
  },
};
export const REPOSITORY_WORDS: ReadonlySet<string> = new Set(['repository', 'repo', 'dao']);
export const MANAGER_WORDS: ReadonlySet<string> = new Set([
  'manager',
  'em',
  'entitymanager',
  'tx',
  'trx',
  'txn',
]);
const REPOSITORY_GETTERS = new Set(['getRepository', 'getCustomRepository']);
const GLOBAL_OBJECTS = new Set([
  'Object',
  'Array',
  'Promise',
  'Map',
  'Set',
  'JSON',
  'Math',
  'Reflect',
  'Number',
  'String',
  'Date',
  'Buffer',
  'Symbol',
  'Intl',
  'Proxy',
  'WeakMap',
  'WeakSet',
]);
const MODEL_NAME = /^[A-Z]/u;

type Receiver = Pick<ChainStep, 'name' | 'args'>;

export function methodsOf(orm: ModelOrm, kind: OrmKind): ReadonlySet<string> {
  return METHODS[orm][kind];
}

function receiverOf({ root, steps }: CallChain): Receiver {
  const previous = steps.at(PENULTIMATE);
  return steps.length >= 2 && previous !== undefined ? previous : { name: root, args: undefined };
}

type ModelQuery = {
  readonly chain: CallChain;
  readonly method: ChainStep | undefined;
  readonly kind: OrmKind;
  readonly orms: readonly string[];
};

function constructedName({ callee }: TSESTree.NewExpression): string | undefined {
  return callee.type === AST_NODE_TYPES.Identifier ? callee.name : undefined;
}

function literalName(node: TSESTree.Node | undefined): string | undefined {
  return node?.type === AST_NODE_TYPES.Literal && typeof node.value === 'string'
    ? node.value
    : undefined;
}

function argumentName(node: TSESTree.Node | undefined): string | undefined {
  if (node?.type === AST_NODE_TYPES.Identifier) {
    return MODEL_NAME.test(node.name) ? node.name : undefined;
  }
  return node?.type === AST_NODE_TYPES.NewExpression ? constructedName(node) : literalName(node);
}

function argumentTable(node: TSESTree.Node | undefined): string | undefined {
  return tableKey(argumentName(node));
}

function delegateName(step: ChainStep | undefined): string | undefined {
  const name = step?.args === undefined ? step?.name : undefined;
  const isDelegate = name !== undefined && !name.startsWith('$') && !MODEL_NAME.test(name);
  return isDelegate ? name : undefined;
}

function prismaModel({ root, steps }: CallChain): string | undefined {
  const client = steps.length >= PRISMA_MIN_STEPS ? steps.at(ANTEPENULTIMATE)?.name : root;
  return isClientName(client) ? delegateName(steps.at(PENULTIMATE)) : undefined;
}

function prisma({ chain, method, kind, orms }: ModelQuery): OrmSite | undefined {
  const matches = orms.includes(PRISMA) && stepIn(methodsOf(PRISMA, kind), method);
  const model = matches && method?.args !== undefined ? prismaModel(chain) : undefined;
  return model === undefined ? undefined : { orm: PRISMA, table: tableKey(model) };
}

function receiverSite(
  orm: string,
  receiver: string,
  args: readonly TSESTree.Node[],
): OrmSite | undefined {
  const last = wordsOf(receiver).at(-1);
  if (last !== undefined && REPOSITORY_WORDS.has(last)) {
    return { orm, table: tableKey(receiver) };
  }
  return last !== undefined && MANAGER_WORDS.has(last)
    ? { orm, table: argumentTable(args[0]) }
    : undefined;
}

function repository({ chain, method, kind, orms }: ModelQuery): OrmSite | undefined {
  const receiver = receiverOf(chain);
  const orm = REPOSITORY_ORMS.find(
    (each) => orms.includes(each) && stepIn(methodsOf(each, kind), method),
  );
  if (orm === undefined || method?.args === undefined || receiver.name === undefined) {
    return undefined;
  }
  if (receiver.args === undefined) {
    return receiverSite(orm, receiver.name, method.args);
  }
  return REPOSITORY_GETTERS.has(receiver.name)
    ? { orm, table: argumentTable(receiver.args[0]) }
    : undefined;
}

function isModelReceiver({ name, args }: Receiver): boolean {
  const text = name ?? '';
  const named = MODEL_NAME.test(text) && !GLOBAL_OBJECTS.has(text);
  return args === undefined && (named || text.endsWith('Model'));
}

function sequelize({ chain, method, kind, orms }: ModelQuery): OrmSite | undefined {
  const receiver = receiverOf(chain);
  const matches = orms.includes(SEQUELIZE) && stepIn(methodsOf(SEQUELIZE, kind), method);
  return matches && method?.args !== undefined && isModelReceiver(receiver)
    ? { orm: SEQUELIZE, table: tableKey(receiver.name) }
    : undefined;
}

export function modelSite(
  chain: CallChain,
  kind: OrmKind,
  orms: readonly string[],
): OrmSite | undefined {
  const query = { chain, method: chain.steps.at(-1), kind, orms };
  return prisma(query) ?? repository(query) ?? sequelize(query);
}
