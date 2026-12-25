import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { staticKey, unwrapped, type Context } from '../../../security/security-values.mts';
import { chainSteps, type QueryChain, type Step } from '../../query-chains.mts';
import { readsNoOrder } from './counted-rows.mts';
import { chainFixesRow, optionsFixRow } from './one-row.mts';
import { relationKeys } from '../relations/prisma-relations.mts';
import { queriedTable, tableName } from './table-names.mts';
import { isUsedUpBatch } from './used-up-batch.mts';

export const PAGE_STEPS: ReadonlySet<string | undefined> = new Set<string | undefined>([
  'limit',
  'offset',
  'take',
  'skip',
]);
const POSITIONS = new Set<string | undefined>(['offset', 'skip', 'cursor']);
const SIZES = new Set<string | undefined>(['limit', 'take']);
const GROUP_STEPS = new Set<string | undefined>(['selectDistinctOn', 'distinctOn']);

function limitOf(steps: readonly Step[]): TSESTree.Node | undefined {
  const [only, ...others] = steps.filter(({ name }) => SIZES.has(name));
  const isPlain = others.length === 0 && !steps.some(({ name }) => GROUP_STEPS.has(name));
  return isPlain ? only?.call.arguments[0] : undefined;
}

function isOne(node: TSESTree.Node | undefined): boolean {
  const value = unwrapped(node);
  return value?.type === AST_NODE_TYPES.Literal && value.value === 1;
}

export function isSingleRow(steps: readonly Step[]): boolean {
  const pages = steps.filter((step) => PAGE_STEPS.has(step.name));
  const [first] = pages;
  return pages.length === 1 && SIZES.has(first?.name) && isOne(first?.call.arguments[0]);
}

export function isOrderFreeChain(
  context: Context,
  chain: QueryChain,
  query: TSESTree.CallExpression,
): boolean {
  if ([...POSITIONS].some((name) => chain.names.has(name))) {
    return false;
  }
  const isSingle = isSingleRow(chain.steps);
  const table = queriedTable(chain.steps, chain.root);
  return (
    chainFixesRow(context, chain) ||
    readsNoOrder(context, query, limitOf(chain.steps)) ||
    isUsedUpBatch(context, { query, filtered: chain, table, isSingle })
  );
}

function optionNamed(
  object: TSESTree.ObjectExpression,
  isWanted: (key: string | undefined) => boolean,
): TSESTree.Node | undefined {
  const found = object.properties.find((property) => isWanted(staticKey(property)));
  return found?.type === AST_NODE_TYPES.Property ? found.value : undefined;
}

export function isOrderFreeFind(
  context: Context,
  call: TSESTree.CallExpression,
  options: TSESTree.ObjectExpression,
): boolean {
  if (optionNamed(options, (key) => POSITIONS.has(key)) !== undefined) {
    return false;
  }
  const size = optionNamed(options, (key) => SIZES.has(key));
  const isSingle = isOne(size);
  const where = optionNamed(options, (key) => key === 'where');
  const groups = optionNamed(options, (key) => key === 'distinct');
  const steps = chainSteps(call).steps.slice(-1);
  const filtered = { steps, names: new Set(steps.map(({ name }) => name)) };
  const table = tableName(steps[0]?.object);
  return (
    optionsFixRow(context, where) ||
    readsNoOrder(context, call, groups === undefined ? size : undefined) ||
    isUsedUpBatch(context, { query: call, filtered, table, isSingle })
  );
}

export type Relation = {
  readonly path: readonly string[];
  readonly options: TSESTree.ObjectExpression;
};

export function isOneRelatedRow(
  context: Context,
  call: TSESTree.CallExpression,
  { path, options }: Relation,
): boolean {
  if (optionNamed(options, (key) => POSITIONS.has(key)) !== undefined) {
    return false;
  }
  const model = tableName(chainSteps(call).steps.at(-1)?.object);
  const keys = model === undefined ? undefined : relationKeys(context.filename, model, path);
  return optionsFixRow(
    context,
    optionNamed(options, (key) => key === 'where'),
    keys,
  );
}
