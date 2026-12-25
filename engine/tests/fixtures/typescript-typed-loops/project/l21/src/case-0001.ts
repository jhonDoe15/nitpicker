import type { PrismaClient } from '@prisma/client';
import { createClient, type SupabaseClient } from '@supabase/supabase-js';
import { Octokit } from '@octokit/rest';
declare const prisma: PrismaClient;
declare const supabase: SupabaseClient;
declare const octokit: Octokit;
declare const ids: string[];
declare const lists: string[][];
declare const batches: { ids: string[] }[];
declare const numbers: number[];
declare const stream: { map(run: (id: string) => unknown): void };
declare function chunk(items: string[], size: number): { ids: string[] }[];
declare function chunkText(text: string): string[];
declare function use(value: unknown): void;

async function load(id: string) {
  return prisma.user.findUnique({ where: { id } });
}
const remove = async (id: string) => supabase.from('users').delete().eq('id', id);
async function loadAll(part: string[]) {
  return prisma.user.findMany({ where: { id: { in: part } } });
}
async function loadPart(part: { ids: string[] }) {
  return prisma.user.findMany({ where: { id: { in: part.ids } } });
}
async function issue(number: number) {
  return octokit.rest.issues.get({ issue_number: number });
}
async function refresh() {
  return prisma.user.findMany({ where: { id: { in: ids } } });
}
function clientOf(id: string) {
  return createClient(id, 'key');
}
const users = { load };

class Users {
  async one(id: string) {
    return load(id);
  }
  many() {
    return ids.flatMap(this.one.bind(this));
  }
}

export async function reported() {
  use(await Promise.all(ids.map(load)));
  ids.forEach(remove);
  use(ids.flatMap(users.load));
  const loaded = ids.map(load);
  use(await Promise.all(loaded));
  numbers.forEach(issue);
  ids.forEach(refresh);
  use(await Promise.all(chunkText('text').map(load)));
  use(new Users().many());
}

export async function silent(run: (id: string) => Promise<unknown>) {
  use(await Promise.all(lists.map(loadAll)));
  use(await Promise.all(batches.map(loadPart)));
  use(await Promise.all(chunk(ids, 500).map(loadPart)));
  use(await Promise.all(numbers.map(issue)));
  use(ids.map(clientOf));
  use(ids.map(run));
  stream.map(load);
}

export async function builtOrSent() {
  for (const id of ids) {
    use(supabase.from('users').select().eq('id', id));
    let query = supabase.from('users').select();
    query = query.eq('id', id);
    use(await query);
    await supabase.from('users').insert({ id });
    use(await octokit.request('GET /issues', { id }));
  }
}
