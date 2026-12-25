import knex from 'knex';
export const load = (db: Knex, id: string) => db('users').where({ id }).limit(1);
