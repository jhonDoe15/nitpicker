import type { Knex } from 'knex';
import type { SupabaseClient } from '@supabase/supabase-js';
import type { Octokit } from '@octokit/rest';
declare const db: Knex;
declare const supabase: SupabaseClient;
declare const octokit: Octokit;
declare const ids: string[];
declare const rows: { id: string }[];
declare const tables: any[];
declare const query: string;
declare const day: any;
declare function use(...values: unknown[]): any;
class Walk {
  hasNextPage = true;
  endCursor: any;
  seen: any[] = [];
  add(answer: any) {
    this.endCursor = answer.cursor;
  }
}

export async function aUserLookedUpByToken() {
  for (const id of ids) {
    use(await supabase.auth.getUser(id));
  }
}

export async function oneRowPerPage() {
  let from = '';
  while (true) {
    const { data } = await supabase.from('users').select().gt('id', from).limit(1);
    if (!data?.length) break;
    use(data);
    from = data[data.length - 1].id;
  }
}

export async function aWalkDownTheFirstChild() {
  let from = '';
  while (true) {
    const { data } = await supabase.from('users').select().gt('id', from).limit(500);
    if (!data?.length) break;
    use(data);
    from = data[0].id;
  }
}

export async function pagesThatNeverEnd() {
  let from = '';
  while (true) {
    const { data } = await supabase.from('users').select().gt('id', from).limit(500);
    use(data);
    from = data[data.length - 1].id;
  }
}

export async function pagesAfterTheLastRowForEachItem() {
  let from = '';
  let at = 0;
  while (at < ids.length) {
    const id = ids[at++];
    const { data } = await supabase.from(id).select().gt('id', from).gt('owner', id).limit(500);
    if (!data.length) break;
    from = data[data.length - 1].id;
  }
}

export async function anItemOfTheObjectThatHoldsTheCursor() {
  const walk = new Walk();
  while (walk.hasNextPage) {
    const id = ids.shift();
    const answer = await octokit.graphql(query, { id, cursor: walk.endCursor });
    walk.add(answer);
  }
}

export async function anObjectWhoseCursorNeverMoves() {
  const walk = new Walk();
  let at = 0;
  while (at < 9) {
    const answer = await octokit.graphql(query, { cursor: walk.endCursor });
    use(answer);
    at++;
  }
}

export async function anObjectWithACursorInAList() {
  for (const walk of tables) {
    const answer = await octokit.graphql(query, { cursor: walk.endCursor });
    walk.endCursor = answer.cursor;
    if (!walk.endCursor) break;
  }
}

export async function anAddressReadFromEachPage() {
  for await (const page of octokit.paginate.iterator('GET /issues')) {
    await supabase.from('pages').upsert({ url: page.url });
  }
}

export async function anItemKeptInAConstantBesideACursor() {
  let token = day;
  for (let i = 0; i < rows.length; i++) {
    const row = rows[i];
    const answer = await octokit.graphql(query, { id: row.id, token });
    token = answer.token;
    if (!token) break;
  }
}

export async function aFieldOfAnItemKeptInAConstant() {
  let token = day;
  for (let i = 0; i < rows.length; i++) {
    const row = rows[i];
    const { id } = row;
    const answer = await octokit.graphql(query, { id, token });
    token = answer.token;
    if (!token) break;
  }
}

export async function anItemKeptInAConstantBesideAPageNumber() {
  for (let page = 0; page < rows.length; page++) {
    const row = rows[page];
    const found: any = await db('users').where({ page, id: row.id });
    if (found.length < 1) break;
  }
}

export async function queriesThatAreHandedOn() {
  const built = ids.map((id) => db('users').where({ id }));
  use(await Promise.all(built));
}

export async function queriesThatRunOneByOne() {
  for (const id of ids) {
    use(await db('users').where({ id }));
  }
}

export async function queriesThatAnAsyncCallbackRuns() {
  ids.map(async (id) => db('users').where({ id }));
}
