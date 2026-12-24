import type { TSESTree } from '@typescript-eslint/utils';
import { AST_NODE_TYPES } from '@typescript-eslint/utils';
import { wordsOf as untypedWordsOf } from '../../../../../../../shared/naming/secret-words.mts';
import {
  firstString,
  type CallChain,
  type ChainStep,
  type OrmKind,
  type OrmSite,
} from './chains.mts';
import { tableKey } from './table-names.mts';

const wordsOf: (name: string) => string[] = untypedWordsOf;

const INSERT = 'insert';
const UPDATE = 'update';
const DELETE = 'delete';
const WRITE = 'write';
const DRIZZLE = 'drizzle';
const KYSELY = 'kysely';
const TYPEORM = 'typeorm';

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
  KYSELY,
  'prisma',
  DRIZZLE,
]);
const KYSELY_WRITE_STARTS = new Set([
  'insertInto',
  'updateTable',
  'deleteFrom',
  'replaceInto',
  'mergeInto',
]);
const KNEX_WRITES = new Set([
  INSERT,
  UPDATE,
  'del',
  DELETE,
  'upsert',
  'truncate',
  'increment',
  'decrement',
]);
export const KNEX_TABLE_STEPS: ReadonlySet<string> = new Set(['table', 'from', 'into']);
const DRIZZLE_WRITES = new Set([INSERT, UPDATE, DELETE]);
export const DRIZZLE_READS: ReadonlySet<string> = new Set(['select', 'selectDistinct']);
export const DRIZZLE_FIND: ReadonlySet<string> = new Set(['findFirst', 'findMany']);
const QUERY_BUILDER_WRITES = new Set([INSERT, UPDATE, DELETE, 'softDelete', 'restore']);
const QUERY_BUILDER_TABLES = new Set(['into', 'from', UPDATE]);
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
const QUERY_BUILDER_FROM = new Set(['from']);
const REPOSITORY_WORDS = new Set(['repository', 'repo']);

type Recognizer = (chain: CallChain, kind: OrmKind) => OrmSite | undefined;

export function isClientName(name: string | undefined): boolean {
  return typeof name === 'string' && wordsOf(name).some((word) => CLIENT_WORDS.has(word));
}

export function stepIn(names: ReadonlySet<string>, step: ChainStep | undefined): boolean {
  return step?.name !== undefined && names.has(step.name);
}

function isTableArgument(node: TSESTree.Node | undefined): boolean {
  return (
    node?.type === AST_NODE_TYPES.Identifier ||
    (node?.type === AST_NODE_TYPES.MemberExpression && !node.computed)
  );
}

function tableOfArgument(node: TSESTree.Node | undefined): string | undefined {
  if (node?.type === AST_NODE_TYPES.Identifier) {
    return tableKey(node.name);
  }
  return node?.type === AST_NODE_TYPES.MemberExpression && !node.computed
    ? tableKey(node.property.name)
    : undefined;
}

function kysely({ steps }: CallChain, kind: OrmKind): OrmSite | undefined {
  const start = steps.find((step) => step.args !== undefined && step.name === 'selectFrom');
  const write = steps.find((step) => stepIn(KYSELY_WRITE_STARTS, step));
  const step = kind === WRITE ? write : start;
  return step === undefined ? undefined : { orm: KYSELY, table: tableKey(firstString(step.args)) };
}

function drizzleWrite(step: ChainStep | undefined): OrmSite | undefined {
  const table = step?.args?.[0];
  return isTableArgument(table) ? { orm: DRIZZLE, table: tableOfArgument(table) } : undefined;
}

function drizzleRead(steps: readonly ChainStep[]): OrmSite | undefined {
  const from = steps.find((step) => step.name === 'from' && step.args?.[0] !== undefined);
  return from === undefined ? undefined : { orm: DRIZZLE, table: tableOfArgument(from.args?.[0]) };
}

function startsOnClient({ root, steps }: CallChain, index: number): boolean {
  if (index === 0) {
    return isClientName(root);
  }
  const previous = steps[index - 1];
  return previous?.args === undefined && isClientName(previous?.name);
}

function drizzle(chain: CallChain, kind: OrmKind): OrmSite | undefined {
  const { steps } = chain;
  const names = kind === WRITE ? DRIZZLE_WRITES : DRIZZLE_READS;
  const index = steps.findIndex((step) => stepIn(names, step) && step.args !== undefined);
  if (index === -1 || !startsOnClient(chain, index)) {
    return undefined;
  }
  return kind === WRITE ? drizzleWrite(steps[index]) : drizzleRead(steps.slice(index));
}

function drizzleFind({ steps }: CallChain): OrmSite | undefined {
  const index = steps.findIndex((step) => step.name === 'query' && step.args === undefined);
  const method = steps[index + 2];
  const isFind = index !== -1 && stepIn(DRIZZLE_FIND, method) && method?.args !== undefined;
  return isFind ? { orm: DRIZZLE, table: tableKey(steps[index + 1]?.name) } : undefined;
}

function knexTable(steps: readonly ChainStep[]): string | undefined {
  const step = steps.find(
    (each) =>
      each.args !== undefined &&
      firstString(each.args) !== undefined &&
      (stepIn(KNEX_TABLE_STEPS, each) || isClientName(each.name)),
  );
  return step === undefined ? undefined : tableKey(firstString(step.args));
}

function knex({ steps }: CallChain, kind: OrmKind): OrmSite | undefined {
  const writes = steps.some((step) => step.args !== undefined && stepIn(KNEX_WRITES, step));
  const table = knexTable(steps);
  const matches = kind === WRITE ? writes : !writes;
  return table !== undefined && matches ? { orm: 'knex', table } : undefined;
}

function builderOwnerTable({ root, steps }: CallChain, index: number): string | undefined {
  const owner = (index === 0 ? root : steps[index - 1]?.name) ?? '';
  const repository = wordsOf(owner).some((word) => REPOSITORY_WORDS.has(word));
  return repository ? tableKey(owner) : undefined;
}

function entityArgument(node: TSESTree.Node | undefined): TSESTree.Node | undefined {
  const isEntity = node?.type === AST_NODE_TYPES.Identifier && /^[A-Z]/u.test(node.name);
  return isEntity ? node : undefined;
}

function namedTable(step: ChainStep): string | undefined {
  return tableOfArgument(step.args?.[0]) ?? tableKey(firstString(step.args));
}

function namesOther(named: ChainStep | undefined): boolean {
  return (
    named !== undefined &&
    (named.name !== UPDATE || named.args?.[0]?.type === AST_NODE_TYPES.MemberExpression)
  );
}

function queryBuilderTable(
  chain: CallChain,
  index: number,
  names: ReadonlySet<string>,
): string | undefined {
  const { steps } = chain;
  const named = steps.find((step) => stepIn(names, step) && step.args?.[0] !== undefined);
  const table =
    named === undefined
      ? tableOfArgument(entityArgument(steps[index]?.args?.[0]))
      : namedTable(named);
  return namesOther(named) ? table : (table ?? builderOwnerTable(chain, index));
}

function writesAt(steps: readonly ChainStep[]): number {
  return steps.findIndex((step) => stepIn(QUERY_BUILDER_WRITES, step) && step.args !== undefined);
}

function builderRead(chain: CallChain, index: number): OrmSite | undefined {
  const { steps } = chain;
  const last = steps.at(-1)?.name;
  const isRead = last !== undefined && QUERY_BUILDER_READS.has(last) && writesAt(steps) === -1;
  const table = isRead ? queryBuilderTable(chain, index, QUERY_BUILDER_FROM) : undefined;
  return table === undefined ? undefined : { orm: TYPEORM, table };
}

function builderWrite(chain: CallChain, index: number): OrmSite | undefined {
  const { steps } = chain;
  const executes = steps.at(-1)?.name === 'execute';
  return writesAt(steps) > index && executes
    ? { orm: TYPEORM, table: queryBuilderTable(chain, index, QUERY_BUILDER_TABLES) }
    : undefined;
}

function queryBuilder(chain: CallChain, kind: OrmKind): OrmSite | undefined {
  const index = chain.steps.findIndex((step) => step.name === 'createQueryBuilder');
  if (index === -1) {
    return undefined;
  }
  return kind === 'read' ? builderRead(chain, index) : builderWrite(chain, index);
}

const BUILDERS: readonly (readonly [string, Recognizer])[] = [
  [KYSELY, kysely],
  [DRIZZLE, drizzle],
  [DRIZZLE, drizzleFind],
  [TYPEORM, queryBuilder],
  ['knex', knex],
];

export function builderSite(
  chain: CallChain,
  kind: OrmKind,
  orms: readonly string[],
): OrmSite | undefined {
  for (const [orm, recognize] of BUILDERS) {
    const site = orms.includes(orm) ? recognize(chain, kind) : undefined;
    if (site !== undefined) {
      return site;
    }
  }
  return undefined;
}
