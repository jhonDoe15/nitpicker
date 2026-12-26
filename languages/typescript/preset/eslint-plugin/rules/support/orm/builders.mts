import type { TSESTree } from '@typescript-eslint/utils';
import { AST_NODE_TYPES } from '@typescript-eslint/utils';
import { wordsOf } from '../../../../../../../shared/naming/secret-words.mts';
import { stringValue } from '../../security/security-values.mts';
import { calleeNameOf } from '../../typed/syntax-views.mts';
import { firstString, type CallChain, type ChainStep, type OrmSite } from './chains.mts';
import { tableKey } from './table-names.mts';

const CLIENT_WORDS = new Set([
  'db',
  'tx',
  'trx',
  'txn',
  'knex',
  'database',
  'connection',
  'conn',
  'transaction',
  'kysely',
  'prisma',
  'drizzle',
]);
const KNEX_WRITES = new Set([
  'insert',
  'update',
  'del',
  'delete',
  'upsert',
  'truncate',
  'increment',
  'decrement',
]);
export const KNEX_TABLE_STEPS: ReadonlySet<string> = new Set(['table', 'from', 'into']);
export const DRIZZLE_READS: ReadonlySet<string> = new Set(['select', 'selectDistinct']);
export const DRIZZLE_FIND: ReadonlySet<string> = new Set(['findFirst', 'findMany']);
const QUERY_BUILDER_WRITES = new Set(['insert', 'update', 'delete', 'softDelete', 'restore']);
const QUERY_BUILDER_READS = new Set([
  'getMany',
  'getOne',
  'getRawMany',
  'getRawOne',
  'getManyAndCount',
  'getCount',
  'getExists',
  'getOneOrFail',
]);
const REPOSITORY_WORDS = new Set(['repository', 'repo']);

export function isClientName(name: string | undefined): boolean {
  return name !== undefined && wordsOf(name).some((word) => CLIENT_WORDS.has(word));
}

export function stepIn(names: ReadonlySet<string>, step: ChainStep | undefined): boolean {
  return step?.name !== undefined && names.has(step.name);
}

function callsOneOf(steps: readonly ChainStep[], names: ReadonlySet<string>): boolean {
  return steps.some((step) => step.args !== undefined && stepIn(names, step));
}

function fromArgument(steps: readonly ChainStep[]): TSESTree.Node | undefined {
  return steps.find((step) => step.name === 'from' && step.args?.[0] !== undefined)?.args?.[0];
}

function kysely({ steps }: CallChain): OrmSite | undefined {
  const start = steps.find((step) => step.args !== undefined && step.name === 'selectFrom');
  return start === undefined ? undefined : { table: tableKey(firstString(start.args)) };
}

function stepBefore({ root, steps }: CallChain, index: number): ChainStep | undefined {
  return index === 0 ? { name: root, args: undefined } : steps[index - 1];
}

function drizzle(chain: CallChain): OrmSite | undefined {
  const { steps } = chain;
  const index = steps.findIndex((step) => stepIn(DRIZZLE_READS, step) && step.args !== undefined);
  const client = stepBefore(chain, index);
  if (client?.args !== undefined || !isClientName(client?.name)) {
    return undefined;
  }
  const from = fromArgument(steps.slice(index));
  return from === undefined ? undefined : { table: tableKey(calleeNameOf(from)) };
}

function drizzleFind({ steps }: CallChain): OrmSite | undefined {
  const index = steps.findIndex((step) => step.name === 'query' && step.args === undefined);
  const [, table, method] = index === -1 ? [] : steps.slice(index);
  const isFind = method?.args !== undefined && stepIn(DRIZZLE_FIND, method);
  return isFind ? { table: tableKey(table?.name) } : undefined;
}

function knex({ steps }: CallChain): OrmSite | undefined {
  const named = steps
    .filter((step) => stepIn(KNEX_TABLE_STEPS, step) || isClientName(step.name))
    .map((step) => firstString(step.args))
    .find((name) => name !== undefined);
  const table = tableKey(named);
  return table === undefined || callsOneOf(steps, KNEX_WRITES) ? undefined : { table };
}

function entityTable(node: TSESTree.Node | undefined): string | undefined {
  const isEntity = node?.type === AST_NODE_TYPES.Identifier && /^[A-Z]/u.test(node.name);
  return isEntity ? tableKey(node.name) : undefined;
}

function ownerTable(owner = ''): string | undefined {
  return wordsOf(owner).some((word) => REPOSITORY_WORDS.has(word)) ? tableKey(owner) : undefined;
}

function queryBuilderTable(chain: CallChain, index: number): string | undefined {
  const { steps } = chain;
  const from = fromArgument(steps);
  return from === undefined
    ? (entityTable(steps[index]?.args?.[0]) ?? ownerTable(stepBefore(chain, index)?.name))
    : (tableKey(calleeNameOf(from)) ?? tableKey(stringValue(from)));
}

function queryBuilder(chain: CallChain): OrmSite | undefined {
  const { steps } = chain;
  const index = steps.findIndex((step) => step.name === 'createQueryBuilder');
  const isRead =
    index !== -1 &&
    stepIn(QUERY_BUILDER_READS, steps.at(-1)) &&
    !callsOneOf(steps, QUERY_BUILDER_WRITES);
  const table = isRead ? queryBuilderTable(chain, index) : undefined;
  return table === undefined ? undefined : { table };
}

export function builderSite(chain: CallChain): OrmSite | undefined {
  return (
    kysely(chain) ?? drizzle(chain) ?? drizzleFind(chain) ?? queryBuilder(chain) ?? knex(chain)
  );
}
