import knex from 'knex';
export const f1 = (db, given) => knex('t').whereIn('id', given.ids ?? []);
