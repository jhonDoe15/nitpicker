import type { Knex } from 'knex';
declare const db: Knex;
declare const ids: string[];
declare const pages: { id: string; text: string; tags: string[] }[];
declare const tables: string[];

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

export async function windowOfFixedStart(start: number) {
  for (const table of tables) {
    await db(table).whereIn('id', ids.slice(0, start)).del();
  }
}
