import { AST_NODE_TYPES } from '@typescript-eslint/utils';
import type { TSESTree } from '@typescript-eslint/utils';
import { wordsOf } from '../../../../../../../shared/naming/secret-words.mts';
import { stringValue } from '../../security/security-values.mts';
import { nameOf } from '../../typed/node-views.mts';
import { isClientName, stepIn } from './builders.mts';
import type { CallChain, ChainStep, OrmSite } from './chains.mts';
import { tableKey } from './table-names.mts';

const FIND_ONE = 'findOne';
const PENULTIMATE = -2;
const ANTEPENULTIMATE = -3;

export const PRISMA_READS: ReadonlySet<string> = new Set([
  'findUnique',
  'findFirst',
  'findMany',
  'findUniqueOrThrow',
  'findFirstOrThrow',
  'count',
]);
export const REPOSITORY_READS: ReadonlySet<string> = new Set([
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
]);
export const SEQUELIZE_READS: ReadonlySet<string> = new Set([
  FIND_ONE,
  'findAll',
  'findByPk',
  'findAndCountAll',
  'count',
]);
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

type CalledStep = ChainStep & { readonly args: readonly TSESTree.Node[] };
type Read = { readonly chain: CallChain; readonly method: CalledStep };

function receiverOf({ root, steps }: CallChain): ChainStep {
  return steps.at(PENULTIMATE) ?? { name: root, args: undefined };
}

function argumentTable(node: TSESTree.Node | undefined): string | undefined {
  if (node?.type === AST_NODE_TYPES.Identifier) {
    return MODEL_NAME.test(node.name) ? tableKey(node.name) : undefined;
  }
  return tableKey(
    node?.type === AST_NODE_TYPES.NewExpression ? nameOf(node.callee) : literalText(node),
  );
}

function literalText(node: TSESTree.Node | undefined): string | undefined {
  return node?.type === AST_NODE_TYPES.Literal ? stringValue(node) : undefined;
}

function delegateName(model: ChainStep | undefined): string | undefined {
  if (model?.name === undefined || model.args !== undefined) {
    return undefined;
  }
  return model.name.startsWith('$') || MODEL_NAME.test(model.name) ? undefined : model.name;
}

function prisma({ chain: { root, steps }, method }: Read): OrmSite | undefined {
  const client = steps.length > 2 ? steps.at(ANTEPENULTIMATE)?.name : root;
  const delegate = delegateName(steps.at(PENULTIMATE));
  return stepIn(PRISMA_READS, method) && isClientName(client) && delegate !== undefined
    ? { table: tableKey(delegate) }
    : undefined;
}

function repository({ chain, method }: Read): OrmSite | undefined {
  const { name, args } = receiverOf(chain);
  if (!stepIn(REPOSITORY_READS, method) || name === undefined) {
    return undefined;
  }
  if (args !== undefined) {
    return REPOSITORY_GETTERS.has(name) ? { table: argumentTable(args[0]) } : undefined;
  }
  const last = wordsOf(name).at(-1) ?? '';
  if (REPOSITORY_WORDS.has(last)) {
    return { table: tableKey(name) };
  }
  return MANAGER_WORDS.has(last) ? { table: argumentTable(method.args[0]) } : undefined;
}

function sequelize({ chain, method }: Read): OrmSite | undefined {
  const { name = '', args } = receiverOf(chain);
  const isModel = (MODEL_NAME.test(name) && !GLOBAL_OBJECTS.has(name)) || name.endsWith('Model');
  return stepIn(SEQUELIZE_READS, method) && args === undefined && isModel
    ? { table: tableKey(name) }
    : undefined;
}

export function modelSite(chain: CallChain): OrmSite | undefined {
  const { name, args } = chain.steps.at(-1) ?? {};
  if (args === undefined) {
    return undefined;
  }
  const read = { chain, method: { name, args } };
  return prisma(read) ?? repository(read) ?? sequelize(read);
}
