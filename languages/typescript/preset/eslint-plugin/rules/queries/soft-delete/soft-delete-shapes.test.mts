import { typescriptRuleTester } from '../../../test-support/rule-tester.mts';
import { filterEntry } from './columns.mts';
import { rule } from './no-unfiltered-soft-delete-read.mts';

const ORMS = ['typeorm', 'prisma', 'drizzle', 'kysely', 'knex'];
const COLUMN = [filterEntry('asset', { column: 'deletedAt' })];
const HELPER = [filterEntry('asset', { helper: 'notDeleted' })];

function valid(code: string, filters = COLUMN) {
  return { code, options: [{ orms: ORMS, filters }] };
}

function invalid(code: string, filters = COLUMN) {
  return { code, options: [{ orms: ORMS, filters }], errors: [{ messageId: 'unfiltered' }] };
}

const kysely = (chain: string) =>
  `async function f(db, join, posts) { return db.${chain}.execute(); }`;
const readAsset = kysely("selectFrom('asset').selectAll()");

typescriptRuleTester().run('no-unfiltered-soft-delete-read query shapes', rule, {
  valid: [
    { code: readAsset },
    valid(kysely("selectFrom('album').selectAll()"), ['asset']),
    valid(
      kysely(
        "selectFrom('asset').where(\"asset\".concat('x'), '=', 1).where('asset.deletedAt', 'is', null)",
      ),
    ),
    valid(kysely("selectFrom('asset').where(`asset.deletedAt is ${join}`)")),
    valid(
      "class S { find() { return this.assetRepository.find({ where: { 'deletedAt': null } }); } }",
    ),
  ],
  invalid: [
    invalid(readAsset, HELPER),
    invalid(kysely("selectFrom('asset').innerJoin('public.album', 'a', 'b')")),
    invalid(kysely("selectFrom('album').innerJoin('asset as a', 'a.albumId', 'album.id')")),
    invalid(kysely("selectFrom('album').leftJoin(asset, join)")),
    invalid(kysely("selectFrom('asset').innerJoin((eb) => eb, (j) => j)")),
  ],
});
