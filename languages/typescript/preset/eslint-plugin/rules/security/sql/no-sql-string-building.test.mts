import { typescriptRuleTester } from '../../../test-support/rule-tester.mts';
import {
  rule as noSqlStringBuilding,
  taggedForm as untypedTaggedForm,
} from './no-sql-string-building.mts';

const taggedForm: (library?: string) => string = untypedTaggedForm;
const tester = typescriptRuleTester();
const built = (kind: string) => [{ messageId: 'sqlBuilt', data: { kind, tagged: taggedForm() } }];
const template = built('a template literal');
const concatenation = built('concatenation');
const DIAMONDS = 7;
const sharedInertParts = [
  `const part0 = \`\${Number(n)}\${Number(n)}\${Number(n)}\`;`,
  ...Array.from(
    { length: DIAMONDS },
    (_, index) =>
      `const part${String(index + 1)} = c ? part${String(index)} : part${String(index)};`,
  ),
  `export const find = () => pool.query(\`SELECT * FROM t WHERE x = \${part${String(DIAMONDS)}}\`);`,
].join('\n');

tester.run('no-sql-string-building', noSqlStringBuilding, {
  valid: [
    sharedInertParts,
    'export const f = (box, n) => { box.sql += "x"; n -= 1; return n; };',
    'export const find = (id) => pool.query("SELECT * FROM users WHERE id = $1", [id]);',
    'export const find = (id) => pool.query("SELECT * FROM users WHERE id = ?", [id]);',
    'export const find = (id) => db.execute(`SELECT * FROM users WHERE id = :id`, { id });',
    'export const find = (id) => sql`SELECT * FROM users WHERE id = ${id}`;',
    'export const find = (id) => prisma.$queryRaw`SELECT * FROM users WHERE id = ${id}`;',
    'const TABLE = "users"; export const find = (id) => pool.query(`SELECT * FROM ${TABLE} WHERE id = $1`, [id]);',
    'const COLUMNS = "id, name"; export const all = () => pool.query("SELECT " + COLUMNS + " FROM users");',
    'const BASE = "SELECT * FROM users"; export const all = () => pool.query(BASE + " ORDER BY name");',
    'export const page = (n) => pool.query(`SELECT * FROM users LIMIT ${Number(n)}`);',
    'export const page = (n) => pool.query(`SELECT * FROM users LIMIT ${Math.min(n, 100)}`);',
    ...['~id', 'void id', '-id', '!id', 'typeof id', 'delete box.id'].map(
      (value) =>
        `export const find = (id, box) => db.query(\`select * from t where a = \${${value}}\`);`,
    ),
    'export const page = (items) => pool.query(`SELECT * FROM users LIMIT ${items.length}`);',
    'export const many = (ids) => pool.query(`SELECT * FROM users WHERE id IN (${ids.map(() => "?").join(",")})`, ids);',
    'export const many = (ids) => { const marks = ids.map((_, i) => `$${i + 1}`).join(", "); return pool.query(`SELECT * FROM users WHERE id IN (${marks})`, ids); };',
    'export const find = (name) => pool.query(`SELECT * FROM users WHERE name = ${mysql.escape(name)}`);',
    'export const message = (name) => `Select the item from ${name}`;',
    'export const label = (name) => "Update " + name + " settings";',
    'export const greeting = (name) => `Hello ${name}, welcome to the app`;',
    'export const log = (id) => logger.info(`query for user ${id} finished`);',
    'export const path = (id) => "/users/" + id + "/orders";',
    'export const find = (id) => cache.get(`user:${id}`);',
    'import format from "pg-format"; export const find = (t, id) => pool.query(format("SELECT * FROM %I WHERE id = %L", t, id));',
    'export const total = (a, b) => a + b;',
    'export const query = (client, text) => client.query(text);',
    'export const q = "SELECT * FROM users WHERE active = 1";',
    'export const q = `SELECT *\n FROM users\n WHERE active = 1`;',
  ],
  invalid: [
    {
      code: 'export const find = (id) => pool.query("SELECT * FROM users WHERE id = " + id);',
      errors: concatenation,
    },
    {
      code: 'export const find = (id) => pool.query(`SELECT * FROM users WHERE id = ${id}`);',
      errors: template,
    },
    {
      code: 'export const find = (name) => pool.query("SELECT * FROM users WHERE name = \'" + name + "\'");',
      errors: concatenation,
    },
    {
      code: 'export const find = (id) => { const sql = `SELECT * FROM users WHERE id = ${id}`; return pool.query(sql); };',
      errors: template,
    },
    {
      code: 'export const find = (id) => { let sql = "SELECT * FROM users WHERE id = " + id; return db.execute(sql); };',
      errors: concatenation,
    },
    {
      code: 'export const find = (id) => pool.query({ text: `SELECT * FROM users WHERE id = ${id}`, values: [] });',
      errors: template,
    },
    {
      code: 'export const find = (id) => knex.raw(`select * from users where id = ${id}`);',
      errors: template,
    },
    {
      code: 'export const find = (id) => prisma.$queryRawUnsafe(`SELECT * FROM users WHERE id = ${id}`);',
      errors: template,
    },
    {
      code: 'export const find = (id) => sequelize.query("SELECT * FROM users WHERE id = " + id, { type: "SELECT" });',
      errors: concatenation,
    },
    {
      code: 'export const find = (id) => connection.execute("DELETE FROM users WHERE id = " + id);',
      errors: concatenation,
    },
    {
      code: "export const add = (name) => db.run(`INSERT INTO users (name) VALUES ('${name}')`);",
      errors: template,
    },
    {
      code: "export const rename = (id, name) => db.exec(`UPDATE users SET name = '${name}' WHERE id = ${id}`);",
      errors: template,
    },
    {
      code: 'const { query } = pool; export const find = (id) => query(`select * from users where id = ${id}`);',
      errors: template,
    },
    {
      code: 'const run = pool.query.bind(pool); export const find = (id) => run(`select * from users where id = ${id}`);',
      errors: template,
    },
    {
      code: 'const run = pool.query; export const find = (id) => run(`select * from users where id = ${id}`);',
      errors: template,
    },
    {
      code: 'export const find = (id) => runQuery(`select * from users where id = ${id}`);',
      errors: template,
    },
    {
      code: 'export const byId = (id) => `SELECT * FROM users WHERE id = ${id}`;',
      errors: template,
    },
    {
      code: 'export const byId = (id) => "SELECT * FROM users WHERE id = " + id;',
      errors: concatenation,
    },
    {
      code: 'export const where = (name) => "WHERE name = \'" + name + "\'";',
      errors: concatenation,
    },
    {
      code: 'export const order = (column) => `SELECT * FROM users ORDER BY ${column}`;',
      errors: template,
    },
    {
      code: 'export const find = (table) => pool.query(`SELECT * FROM ${table} WHERE active = 1`);',
      errors: template,
    },
    {
      code: 'export const find = (id) => pool.query("SELECT * FROM users WHERE id = ".concat(id));',
      errors: built('a string method'),
    },
    {
      code: 'export const find = (id) => pool.query(["SELECT * FROM users WHERE id =", id].join(" "));',
      errors: built('a string method'),
    },
    {
      code: 'import { format } from "node:util"; export const find = (id) => pool.query(format("SELECT * FROM users WHERE id = %s", id));',
      errors: built('a string method'),
    },
    {
      code: 'export const find = (id) => pool.query("SELECT * FROM users WHERE id = $1".replace("$1", id));',
      errors: built('a string method'),
    },
    {
      code: 'export const find = (name, age) => { let sql = "SELECT * FROM users WHERE 1 = 1"; sql += " AND name = \'" + name + "\'"; return pool.query(sql); };',
      errors: [{ messageId: 'sqlBuilt', data: { kind: 'concatenation', tagged: taggedForm() } }],
    },
    {
      code: 'export const find = (name) => { let sql = "SELECT * FROM users WHERE 1 = 1"; if (name) { sql += ` AND name = \'${name}\'`; } return pool.query(sql); };',
      errors: concatenation,
    },
    {
      code: "export const find = (filters) => { const clause = `AND name = '${filters.name}'`; return pool.query(`SELECT * FROM users WHERE active = 1 ${clause}`); };",
      errors: [template, template].flat(),
    },
  ],
});

const statement = 'SELECT * FROM users WHERE';
const marked = (body: string) => `export const find = (ids) => { ${body} };`;
const inList = (list: string) => `pool.query(\`${statement} id IN (\${${list}})\`)`;
const filtered = (list: string) => `pool.query(\`${statement} \${${list}.join(" AND ")}\`)`;

tester.run('no-sql-string-building on lists built in code', noSqlStringBuilding, {
  valid: [
    marked(
      `return ${inList('Array.from({ length: ids.length }, (_, i) => `$${i + 1}`).join(", ")')};`,
    ),
    marked(`return ${inList('ids.map(() => { return "?"; }).join()')};`),
    marked(`return ${inList('["?", ...["?"]].join()')};`),
    marked(`let marks = ["?"]; marks = ids.map(() => "?"); return ${inList('marks.join()')};`),
    marked(
      `const marks = ["?"]; marks[0] = "?"; use(marks.length); return ${inList('marks.join()')};`,
    ),
    marked(`return ${inList('new Array(ids.length).fill("?").join()')};`),
    marked(`return ${inList('Array.from(["?"]).join()')};`),
    marked(`return ${inList('["?"].filter(Boolean).join()')};`),
    'export const page = (offset) => pool.query(`SELECT * FROM users OFFSET ${-offset}`);',
    'export const page = (page, size) => pool.query(`SELECT * FROM users OFFSET ${page * size}`);',
    'export const save = (sql, table) => { sql += table; return pool.query(sql); };',
    'export const find = (id) => getOrm().literal("name = " + id);',
    'export const find = (id) => users.where("id = " + id);',
    'export const find = (id) => this.db.where("id = " + id);',
  ],
  invalid: [
    marked(`return ${inList('ids.map(toText).join()')};`),
    marked(`return ${inList('ids.map((id) => { if (!id) return; return id; }).join()')};`),
    marked(`return ${inList('["?", , ids].join()')};`),
    marked(`let marks = ["?"]; marks = ids; return ${inList('marks.join()')};`),
    marked(`let marks = ["?"]; marks++; return ${inList('marks.join()')};`),
    marked(`var marks = ["?"]; var marks = ids; return ${inList('marks.join()')};`),
    marked(`const conditions = []; addFilters(conditions); return ${filtered('conditions')};`),
    marked(`const conditions = []; conditions.join = () => ids; return ${filtered('conditions')};`),
    marked(`const marks = ["?"]; marks.fill(ids); return ${inList('marks.join()')};`),
    marked(`return ${inList('new Array(3).fill().join()')};`),
    marked(`return ${inList('new Array(3).fill(ids).join()')};`),
    marked(`return ${inList('MARKS.join()')};`),
    marked(`return ${inList('["?"].concat(ids).join()')};`),
    marked(`return ${inList('getMarks().join()')};`),
    marked(
      `const known = new Set(); if (!known.has(ids)) throw new Error(); return ${inList('ids')};`,
    ),
    'export const all = () => pool.query(`SELECT * FROM ${TABLE_NAME}`);',
    'export const find = () => pool.query(`SELECT * FROM users WHERE id = ${factory()()}`);',
    'export const find = (id) => pool.query(`SELECT * FROM users WHERE id = ${id.toBase64()}`);',
    'export const page = async () => pool.query(`SELECT * FROM users LIMIT ${await getLimit()}`);',
    'export const find = (id) => getRunner()(`SELECT * FROM users WHERE id = ${id}`);',
  ].map((code) => ({ code, errors: template })),
});

tester.run('no-sql-string-building on builders and appended text', noSqlStringBuilding, {
  valid: [],
  invalid: [
    'export const find = (clause, id) => { clause += id; return knex.whereRaw(clause); };',
    'export const find = (id) => { let clause; clause += id; return knex.whereRaw(clause); };',
    'export const find = (id) => userRepo.createQueryBuilder("u").leftJoin("u.team", "t").where("u.id = " + id);',
    'export const find = (id) => getDb().raw("SELECT * FROM users WHERE id = " + id);',
    'export const find = (id) => pool.query(["SELECT * FROM users WHERE id =", , id].join(" "));',
  ].map((code, index) => ({
    code,
    errors: index === 4 ? built('a string method') : concatenation,
  })),
});

tester.run('no-sql-string-building on a clause with two values', noSqlStringBuilding, {
  valid: [],
  invalid: [
    { code: 'export const find = (a, b) => qb.where(`a = ${a} AND b = ${b}`);', errors: template },
  ],
});

tester.run('no-sql-string-building: formatted starts and unary values', noSqlStringBuilding, {
  valid: [
    'import mysql from "mysql2"; export function f(id) { let sql = mysql.format("SELECT * FROM t WHERE a = ?", [id]); sql += " LIMIT 1"; return pool.query(sql); }',
    'export const f = async (id) => pool.query(`SELECT * FROM t WHERE a = ${typeof id}`);',
  ],
  invalid: [],
});
