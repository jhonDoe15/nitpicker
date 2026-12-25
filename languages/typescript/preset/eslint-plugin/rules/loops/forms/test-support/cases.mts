import { IO_PACKAGES } from '../../../../test-support/projects/io-packages.mts';
import { typedIoProject } from '../../../../test-support/projects/typed-io-project.mts';

const KNEX = [
  'export interface QueryBuilder extends Promise<any[]> {',
  '  select(...columns: string[]): QueryBuilder;',
  '  where(condition: object): QueryBuilder;',
  '  whereIn(column: string, values: readonly unknown[]): QueryBuilder;',
  '  insert(rows: unknown): QueryBuilder;',
  '  update(values: object): QueryBuilder;',
  '  del(): QueryBuilder;',
  '}',
  'export interface Knex {',
  '  (table: string): QueryBuilder;',
  '}',
  'declare function knex(config: object): Knex;',
  'export default knex;',
].join('\n');

const STORE = [
  "import type { Knex } from 'knex';",
  'export function chunk<T>(rows: readonly T[], size: number): any {',
  '  return size > 0 ? [rows] : rows;',
  '}',
  'export async function claimNext(db: Knex): Promise<any> {',
  "  return db('tasks').where({ claimed: false }).select('id');",
  '}',
  'export async function fetchRemote(db: Knex, page: object): Promise<{ list: any[] }> {',
  "  return { list: await db('remote').where(page).select('id') };",
  '}',
].join('\n');

const HEADER = [
  "import type { Knex } from 'knex';",
  "import type { PrismaClient } from '@prisma/client';",
  "import { chunk, claimNext, fetchRemote } from '../store';",
  'declare const db: Knex;',
  'declare const prisma: PrismaClient;',
  'declare const _: any;',
  'declare const ids: string[];',
  'declare const rows: { id: string }[];',
  'declare const total: number;',
  'declare const signal: AbortSignal;',
  'declare function use(value: unknown): void;',
  '',
].join('\n');

type Case = { readonly name: string; readonly code: string; readonly filename?: string };
type Failing = Case & { readonly errors: { readonly messageId: string }[] };
type LoopCases = {
  readonly tester: ReturnType<typeof typedIoProject>['tester'];
  readonly silent: (name: string, statements: string) => Case;
  readonly reported: (name: string, statements: string, messageId?: string) => Failing;
};

export function loopCases(prefix: string): LoopCases {
  const { tester, typed } = typedIoProject(prefix, STORE, {}, { ...IO_PACKAGES, knex: KNEX });
  function body(statements: string) {
    return typed(`${HEADER}export async function run() { ${statements} }`);
  }
  return {
    tester,
    silent: (name: string, statements: string) => ({ name, ...body(statements) }),
    reported: (name: string, statements: string, messageId = 'query') => ({
      name,
      ...body(statements),
      errors: [{ messageId }],
    }),
  };
}
