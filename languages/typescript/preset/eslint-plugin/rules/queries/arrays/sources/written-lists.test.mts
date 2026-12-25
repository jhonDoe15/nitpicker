import { typescriptRuleTester } from '../../../../test-support/rule-tester.mts';
import { rule } from '../no-unbounded-query-array.mts';

const plain = (body: string) => `export async function f(db, ids, row, n) { ${body} }`;
const typeorm = (body: string) =>
  `import { Repository } from 'typeorm';\nexport async function f(repo, ids, n) { ${body} }`;
const invalid = (name: string, codes: readonly string[]) =>
  codes.map((code) => ({ code, errors: [{ messageId: 'inList' as const, data: { name } }] }));

typescriptRuleTester().run('no-unbounded-query-array: placeholders built by hand', rule, {
  valid: [
    plain('return db.all(`select 1 from a where id in (${ids.join(",")})`);'),
    plain('return db.all(`select 1 from a where id in (${ids.map((id) => id.x).join(",")})`);'),
    plain('return db.all(`select 1 from a where id = any(${ids.map(() => "?").join(",")})`);'),
    plain('return db.all(`select 1 from a where id in (${ids.map(() => "?")})`);'),
    plain('return db.all(`select 1 from a where id in (${ids.map(mark).join(",")})`);'),
    plain('return db.all(`select 1 from a where id in (0, ${ids.map(() => "?").join(",")})`);'),
    plain('return db.all("insert into a values (" + ids.map(() => "?").join(",") + ")");'),
    plain(
      'const marks = ids.map(() => "?").join(","); return db.all(`insert into a values (${marks})`);',
    ),
    plain(
      'if (ids.length > 500) throw n; return db.all(`select 1 from a where id in (${ids.map(() => "?").join(",")})`);',
    ),
    plain('const { length } = ids.map(() => "?").join(","); return length;'),
  ],
  invalid: [
    ...invalid('ids', [
      plain(
        'return db.all(`select ${n} from a where id in (` + ids.map(() => "?").join(",") + ")");',
      ),
      plain(
        'return db.all(`select 1 from a where id not in ( ${ids.map(() => "?").join(", ")} )`);',
      ),
      plain('return db.all(`select 1 from a where id in (${ids.map(() => "?::uuid").join()})`);'),
      plain('return db.all("select 1 from a where id in (" + ids.map(() => "?").join(",") + ")");'),
      plain(
        'return db.all(`select ${n} from a ` + `where id IN (` + ids.map(() => `?`).join(",") + `)`);',
      ),
      plain(
        'return db.all(n + " where id in (" + ids.map((_, at) => "$" + (at + 1)).join(",") + ")");',
      ),
      plain(
        'const marks = ids.map((_, at) => { return `$${at + n}::uuid[]`; }).join(","); const where = `id in (${marks})`; return db.all(where);',
      ),
    ]),
    ...invalid('Object.keys(row)', [
      plain(
        'return db.all(`select 1 from a where id in (${Object.keys(row).map(() => "?").join(",")})`);',
      ),
    ]),
  ],
});

typescriptRuleTester().run('no-unbounded-query-array: named lists of TypeORM', rule, {
  valid: [
    typeorm('return repo.createQueryBuilder("u").where("u.id = :id", { id: ids }).getMany();'),
    typeorm('return repo.createQueryBuilder("u").where("u.id IN (:...ids)", n).getMany();'),
    typeorm('return repo.createQueryBuilder("u").where(n, { ids }).getMany();'),
    typeorm(
      'return repo.createQueryBuilder("u").where("u.id IN (:...ids)", { ...n, more: ids }).getMany();',
    ),
    typeorm(
      'if (ids.length === 0) return []; return repo.createQueryBuilder("u").where("u.id IN (:...ids)", { ids }).getMany();',
    ),
    typeorm('return where("u.id IN (:...ids)", { ids });'),
  ],
  invalid: [
    ...invalid('ids', [
      typeorm(
        'return repo.createQueryBuilder("u").where(`u.${n} IN (:...some)`, { some: ids }).getMany();',
      ),
      typeorm(
        'return repo.createQueryBuilder("u").where("u.on").orWhere("u.id NOT IN (:...ids)", { ids, n }).getMany();',
      ),
    ]),
    {
      code: typeorm(
        'return repo.createQueryBuilder("u").where("u.id IN (:...ids) OR u.x IN (:...n)", { ids, n }).getMany();',
      ),
      errors: ['ids', 'n'].map((name) => ({ messageId: 'inList' as const, data: { name } })),
    },
  ],
});
