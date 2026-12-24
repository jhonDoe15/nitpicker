import type { Knex } from 'knex';
declare const db: Knex;
declare const ids: string[];
declare const pages: { id: string; text: string; tags: string[] }[];
declare const tables: string[];
declare function chunkText(text: string): string[];
declare function chunkPages(size: number): { size: number; tags: string[] }[];

export async function textOfOneItem() {
  for (const page of pages) {
    for (let start = 0; start < page.text.length; start += 4000) {
      await db('parts').insert({ text: page.text.slice(start, start + 4000) }).ignore();
    }
    for (const table of tables) {
      await db(table).where({ code: page.id.slice(0, 8) }).del();
    }
  }
}

export async function listOfOneItem() {
  for (const { id, tags } of pages) {
    const end = tags.length;
    const id8 = id.slice(end, 8);
    await db('pages').where({ id: id8 }).del();
    await db('tags').whereIn('name', tags.slice(end - 5, end)).del();
  }
}

export async function partOfTheOuterLoop() {
  for (let start = 0; start < ids.length; start += 500) {
    for (const table of tables) {
      await db(table).whereIn('id', ids.slice(start, start + 500)).del();
    }
  }
}

export async function pieceOfText(text: string) {
  for (const chunk of chunkText(text)) {
    await db('chunks').insert({ text: chunk }).ignore();
  }
  await Promise.all(
    chunkText(text).map(async (chunk) => {
      await db('chunks').insert({ text: chunk }).ignore();
    }),
  );
}

export async function listInAPart() {
  for (const chunk of chunkPages(500)) {
    await db('tags').whereIn('name', chunk.tags).del();
    await db('tags').where({ size: chunk.size }).del();
  }
}

export async function madeOfAPart(text: string) {
  for (let start = 0; start < ids.length; start += 500) {
    const part = ids.slice(start, start + 500);
    const total = Math.max(...part.map((id) => id.length));
    const rows = part.map((id) => ({ id }));
    await db('users').insert(rows).ignore();
    await db('users').where({ total }).del();
  }
}

export async function windowOfFixedStart(start: number) {
  for (const table of tables) {
    await db(table).whereIn('id', ids.slice(0, start)).del();
  }
}
