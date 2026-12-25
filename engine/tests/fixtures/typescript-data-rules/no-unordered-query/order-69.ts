import knex from 'knex';
export async function f1(db, id) { return db('jobs').where({ team: id }).count('*').limit(1); }
export async function f2(db, id) { return db('jobs').where({ team: id }).select(db.raw('AVG(size)')).limit(1); }
export async function f3(db, id) { return db('jobs').where({ team: id }).select(db.raw('MAX(size)')).groupBy('kind').limit(1); }
export async function f4(db, id) { return db('jobs').where({ team: id }).select(db.raw('MAX(size)')).groupByRaw('kind').limit(1); }
