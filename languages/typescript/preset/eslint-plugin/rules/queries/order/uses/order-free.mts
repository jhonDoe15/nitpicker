import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { staticKey, unwrapped, type Context } from '../../../security/security-values.mts';
import { chainSteps, type QueryChain, type Step } from '../../query-chains.mts';
import { onlyCounted } from './counted-rows.mts';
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
    (isSingle && chainFixesRow(context, chain)) ||
    onlyCounted(context, query) ||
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
  const isSingle = isOne(optionNamed(options, (key) => SIZES.has(key)));
  const where = optionNamed(options, (key) => key === 'where');
  const steps = chainSteps(call).steps.slice(-1);
  const filtered = { steps, names: new Set(steps.map(({ name }) => name)) };
  const table = tableName(steps[0]?.object);
  return (
    (isSingle && optionsFixRow(context, where)) ||
    onlyCounted(context, call) ||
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
  if (
    optionNamed(options, (key) => POSITIONS.has(key)) !== undefined ||
    !isOne(optionNamed(options, (key) => SIZES.has(key)))
  ) {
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
