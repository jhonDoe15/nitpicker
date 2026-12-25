import { GENERIC_FORM } from '../advice/batch-forms.mts';
import { rule as ioInLoop } from '../no-io-in-loop.mts';
import { IO_PACKAGES } from '../../../test-support/projects/io-packages.mts';
import { typedIoProject } from '../../../test-support/projects/typed-io-project.mts';

const CLIENTS = {
  '@supabase/postgrest-js': [
    'export interface PostgrestBuilder extends PromiseLike<{ data: any; error: any }> {',
    '  select(columns?: string): PostgrestBuilder;',
    '  delete(): PostgrestBuilder;',
    '  insert(rows: object | object[]): PostgrestBuilder;',
    '  eq(column: string, value: unknown): PostgrestBuilder;',
    '  in(column: string, values: readonly unknown[]): PostgrestBuilder;',
    '}',
  ].join('\n'),
  '@supabase/supabase-js': [
    "import type { PostgrestBuilder } from '@supabase/postgrest-js';",
    'export interface SupabaseClient {',
    '  from(table: string): PostgrestBuilder;',
    '  storage: { from(bucket: string): { getPublicUrl(path: string): { data: { publicUrl: string } } } };',
    '}',
    'export declare function createClient(url: string, key: string): SupabaseClient;',
  ].join('\n'),
  '@octokit/graphql': [
    'export interface graphql {',
    '  <T>(query: string, variables?: object): Promise<T>;',
    '  defaults(settings: object): graphql;',
    '}',
    'export declare const graphql: graphql;',
  ].join('\n'),
  '@octokit/rest': [
    'export declare class Octokit {',
    '  constructor(options?: object);',
    '  rest: { issues: { get(options: { issue_number: number }): Promise<{ data: { title: string } }> } };',
    '  request(route: string, options?: object): Promise<{ data: any }>;',
    '}',
  ].join('\n'),
  'graphql-request': [
    'export declare class GraphQLClient {',
    '  constructor(url: string);',
    '  setHeader(name: string, value: string): GraphQLClient;',
    '  request<T>(query: string, variables?: object): Promise<T>;',
    '}',
  ].join('\n'),
};
const USERS = [
  "import type { PrismaClient } from '@prisma/client';",
  'declare const prisma: PrismaClient;',
  'export async function loadUser(id: string) {',
  '  return prisma.user.findUnique({ where: { id } });',
  '}',
  'export async function toKey(id: string) {',
  '  return `user:${id}`;',
  '}',
].join('\n');
const HEADER = [
  "import { graphql } from '@octokit/graphql';",
  "import { Octokit } from '@octokit/rest';",
  "import { createClient, type SupabaseClient } from '@supabase/supabase-js';",
  "import { GraphQLClient } from 'graphql-request';",
  "import { loadUser, toKey } from './store';",
  'declare const supabase: SupabaseClient;',
  'declare const octokit: Octokit;',
  'declare const shop: GraphQLClient;',
  'declare const ids: string[];',
  'declare const numbers: number[];',
  'declare function use(value: unknown): void;',
].join('\n');

const { tester, typed } = typedIoProject('more-clients', USERS, {}, { ...IO_PACKAGES, ...CLIENTS });

function inRun(name: string, statement: string) {
  return { name, ...typed(`${HEADER}\nexport async function run() { ${statement} }`) };
}

function reported(
  name: string,
  statement: string,
  { messageId, callee }: { messageId: string; callee: string },
) {
  return {
    ...inRun(name, statement),
    errors: [{ messageId, data: { callee, form: GENERIC_FORM } }],
  };
}

tester.run('no-io-in-loop with more clients and functions passed by name', ioInLoop, {
  valid: [
    inRun('one query for all rows', "use(await supabase.from('users').delete().in('id', ids));"),
    inRun(
      'the address of a public file',
      "for (const id of ids) { use(supabase.storage.from('avatars').getPublicUrl(id)); }",
    ),
    inRun(
      'a client per tenant',
      "for (const id of ids) { use(createClient(`https://${id}.test`, 'key')); }",
    ),
    inRun(
      'settings of a graphql client',
      'for (const id of ids) { use(graphql.defaults({ headers: { tenant: id } })); }',
    ),
    inRun(
      'a header per tenant',
      "for (const id of ids) { use(new GraphQLClient('https://shop.test').setHeader('tenant', id)); }",
    ),
    inRun('a local function passed by its name', 'use(await Promise.all(ids.map(toKey)));'),
    inRun('a built-in function passed by its name', 'use(numbers.map(String));'),
  ],
  invalid: [
    reported(
      'a row deleted per id',
      "for (const id of ids) { await supabase.from('users').delete().eq('id', id); }",
      { messageId: 'query', callee: '`supabase.from().delete().eq()`' },
    ),
    reported(
      'a row read per id at once',
      "use(await Promise.all(ids.map(async (id) => supabase.from('users').select().eq('id', id))));",
      { messageId: 'concurrentQuery', callee: '`supabase.from().select().eq()`' },
    ),
    reported(
      'a graphql request per id',
      "for (const id of ids) { use(await graphql('query ($id: ID!) { node(id: $id) { id } }', { id })); }",
      { messageId: 'request', callee: '`graphql()`' },
    ),
    reported(
      'a request per issue',
      'for (const number of numbers) { use(await octokit.rest.issues.get({ issue_number: number })); }',
      { messageId: 'request', callee: '`octokit.rest.issues.get()`' },
    ),
    reported(
      'a request per product',
      "for (const id of ids) { use(await shop.request('query ($id: ID!) { product(id: $id) { id } }', { id })); }",
      { messageId: 'request', callee: '`shop.request()`' },
    ),
    reported('a query function passed by its name', 'use(await Promise.all(ids.map(loadUser)));', {
      messageId: 'concurrentQuery',
      callee: '`loadUser()`, which calls `prisma.user.findUnique()`',
    }),
    reported('a query function passed to forEach', 'ids.forEach(loadUser);', {
      messageId: 'query',
      callee: '`loadUser()`, which calls `prisma.user.findUnique()`',
    }),
  ],
});
