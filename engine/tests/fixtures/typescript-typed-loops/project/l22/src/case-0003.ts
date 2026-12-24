import type { Knex } from 'knex';
import { getTableColumns, getTableName } from 'drizzle-orm';
import type { SupabaseClient } from '@supabase/supabase-js';
import type { Octokit } from '@octokit/rest';
declare const db: Knex;
declare const supabase: SupabaseClient;
declare const octokit: Octokit;
declare const ids: string[];
declare const tables: any[];
declare const query: string;
declare function use(...values: unknown[]): any;
declare function last(items: any[]): any;
class Walk {
  hasNextPage = true;
  endCursor: any;
  seen: any[] = [];
  add(answer: any) {
    this.endCursor = answer.cursor;
  }
}

export async function theLogOfAClient() {
  for (const id of ids) {
    octokit.log.info(id);
    octokit.log.debug(id);
  }
}

export async function theNameOfATable() {
  for (const table of tables) {
    use(getTableName(table), getTableColumns(table));
  }
}

export async function theSessionThatTheClientHolds() {
  for (const id of ids) {
    use(id, await supabase.auth.getSession());
    await supabase.auth.startAutoRefresh();
  }
}

export async function pagesAfterTheLastRow() {
  let from = '';
  while (true) {
    const { data } = await supabase.from('users').select().gt('id', from).limit(500);
    if (!data?.length) break;
    use(data);
    from = data[data.length - 1].id;
  }
}

export async function pagesAfterTheRowAtTheEnd() {
  let from = '';
  while (true) {
    const { data } = await supabase.from('users').select().gt('id', from).limit(500);
    if (data.length === 0) break;
    use(data);
    from = data.at(-1).id;
  }
}

export async function pagesAfterTheRowAHelperGives() {
  let from = '';
  while (true) {
    const { data } = await supabase.from('users').select().gt('id', from).limit(500);
    if (data.length < 500) break;
    use(data);
    from = last(data).id;
  }
}

export async function pagesAfterALastRowThatIsKeptFirst() {
  let from = '';
  for (;;) {
    const { data } = await supabase.from('users').select().gt('id', from).limit(500);
    const found = data ?? [];
    const end = found[found.length - 1];
    if (found.length < 500) return;
    from = end.id;
  }
}

export async function pagesAfterTheLastRowOfAnAnswer() {
  let from = '';
  while (true) {
    const res = await supabase.from('users').select().gt('id', from).limit(500);
    if (!res.data?.length) break;
    from = res.data[res.data.length - 1].id;
  }
}

export async function aCursorInAnObjectThatReadsTheAnswer() {
  const walk = new Walk();
  while (walk.hasNextPage) {
    const answer = await octokit.graphql(query, { cursor: walk.endCursor });
    walk.add(answer);
  }
}

export async function aCursorInAnObjectThatIsAssigned() {
  const walk: any = { hasNextPage: true };
  while (walk.hasNextPage) {
    const answer = await octokit.graphql(query, { cursor: walk.endCursor });
    walk.hasNextPage = answer.more;
    walk.endCursor = answer.cursor;
  }
}

export async function aCursorThatItsOwnClassKeeps() {
  class Reader {
    hasNextPage = true;
    endCursor: any;
    async all() {
      while (this.hasNextPage) {
        const answer = await octokit.graphql(query, { cursor: this.endCursor });
        const { page } = answer;
        this.hasNextPage = page.more;
        this.endCursor = page.cursor;
      }
    }
  }
  use(Reader);
}

export async function aCursorInAnObjectOfALoopWithoutATest() {
  const walk: any = {};
  let seen;
  for (;;) {
    const answer = await octokit.graphql(query, { cursor: walk.endCursor });
    seen = answer.id;
    walk.endCursor = answer.cursor;
    if (!walk.endCursor) break;
  }
  use(seen);
}

export async function aCursorInAnObjectThatEndsTheLoop() {
  const walk: any = {};
  while (true) {
    const answer = await octokit.graphql(query, { cursor: walk.endCursor });
    walk.endCursor = answer.cursor;
    if (!walk.endCursor) break;
  }
}

export async function aPageWrittenWhole() {
  for await (const page of octokit.paginate.iterator('GET /issues')) {
    await supabase.from('issues').upsert(page.data.map((each) => ({ id: each.id })));
  }
}

export async function aPageOfAKeptIterator() {
  const pages = octokit.paginate.iterator('GET /issues');
  for await (const { data } of pages) {
    await supabase.from('issues').upsert(data);
  }
}

export async function queriesThatNobodyRuns() {
  ids.map((id) => db('users').where({ id }));
}

export async function queriesThatAreOnlyCounted() {
  const built = ids.map((id) => {
    return db('users').where({ id });
  });
  use(built.length);
}
