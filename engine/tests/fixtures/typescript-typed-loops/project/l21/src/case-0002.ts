import type { Knex } from 'knex';
import { Octokit } from '@octokit/rest';
import { GraphQLClient } from 'graphql-request';
declare const db: Knex;
declare const octokit: Octokit;
declare const shop: GraphQLClient;
declare const ids: string[];
declare const filters: { key: string; value: string }[];
declare function use(value: unknown): void;

function base() {
  return db('users').where({ active: true });
}
function narrowed(query: ReturnType<typeof base>, filter: { key: string; value: string }) {
  return query.where({ [filter.key]: filter.value });
}
function byId(id: string) {
  return db('users').where({ id });
}

export async function onlyBuilt() {
  use(await filters.reduce((query, filter) => narrowed(query, filter), base()));
  let query = base();
  for (const filter of filters) {
    query = narrowed(query, filter);
  }
  use(await query);
  const built = ids.map(byId);
  use(built.length);
}

export async function run() {
  for (const id of ids) {
    use(await byId(id));
    const later = byId(id);
    use(await later);
  }
  use(await Promise.all(ids.map(byId)));
}

export async function pages() {
  let page = 0;
  while (true) {
    const rows = await base().where({ page: page });
    if ((rows ?? []).length < 100) {
      break;
    }
    page += 1;
  }
  for (let page = 1; page <= 20; page++) {
    const answer = await octokit.request('GET /members', { per_page: 100, page });
    const members = answer.data as string[];
    if (members.length < 100) {
      break;
    }
  }
}

export async function cursors() {
  let after: string | null = null;
  for (let step = 0; step < 9; step++) {
    const answer: any = await shop.request('query', { after });
    after = answer.users.pageInfo.endCursor;
    if (after === null) {
      return;
    }
  }
}

export async function perItem() {
  for (let i = 0; i < ids.length; i++) {
    use(await octokit.request('GET /users', { page: ids[i] }));
  }
  let token = '';
  for (let i = 0; i < ids.length; i++) {
    const answer: any = await shop.request('query', { id: ids[i], token });
    token = answer.token;
    if (token === '') {
      break;
    }
  }
  let next = '';
  for (let i = 0; i < 9; i++) {
    const answer: any = await shop.request('query', { next });
    next = answer.next;
  }
  for (let page = 1; page <= 20; page++) {
    use(await octokit.request('GET /members', { page }));
  }
}
