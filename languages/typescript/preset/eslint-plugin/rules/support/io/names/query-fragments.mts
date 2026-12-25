import type { CallView } from '../views/call-shapes.mts';

const DRIZZLE_OPERATORS = new Set<string | undefined>([
  'eq',
  'ne',
  'gt',
  'gte',
  'lt',
  'lte',
  'and',
  'or',
  'not',
  'isNull',
  'isNotNull',
  'inArray',
  'notInArray',
  'like',
  'ilike',
  'notLike',
  'notIlike',
  'between',
  'notBetween',
  'exists',
  'notExists',
  'asc',
  'desc',
  'sql',
  'placeholder',
  'arrayContains',
  'arrayContained',
  'arrayOverlaps',
  'getTableName',
  'getTableColumns',
]);
const SQL_FRAGMENTS = new Set(['raw', 'join', 'identifier', 'placeholder', 'empty']);
const PRISMA_FRAGMENTS = new Set(['sql', 'raw', 'join', 'empty']);

function isDrizzlePackage(pkg: string): boolean {
  return pkg === 'drizzle-orm' || pkg.startsWith('drizzle-orm/');
}

function isPrismaPackage(pkg: string): boolean {
  return pkg === '@prisma/client' || pkg === '.prisma/client' || pkg.startsWith('@prisma/client/');
}

function isDrizzleHelper([first, second, ...rest]: readonly string[]): boolean {
  const isFragment = second !== undefined && first === 'sql' && SQL_FRAGMENTS.has(second);
  return rest.length === 0 && (second === undefined ? DRIZZLE_OPERATORS.has(first) : isFragment);
}

function isPrismaHelper([first, second, ...rest]: readonly string[]): boolean {
  return (
    first === 'Prisma' && second !== undefined && rest.length === 0 && PRISMA_FRAGMENTS.has(second)
  );
}

export function isExpressionHelper(pkg: string, { names }: CallView): boolean {
  if (isDrizzlePackage(pkg)) {
    return isDrizzleHelper(names);
  }
  return isPrismaPackage(pkg) && isPrismaHelper(names);
}
