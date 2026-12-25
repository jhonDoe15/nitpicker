import { typescriptRuleTester } from '../../../../../test-support/rule-tester.mts';
import { rule } from '../../no-unordered-query.mts';
import { on, query, TABLES } from './test-support/one-row-queries.mts';

const page = [{ messageId: 'page' }];
const invite = (filter: string) => query(TABLES, on('invites', filter));
const helped = ([helper, filter]: readonly [string, string]) =>
  query(`${TABLES}\n${helper}`, on('invites', filter));
const many = (code: string) => ({ code, errors: page });
const PICKED = 'const picked = (own, id) => (own ? eq(invites.code, id) : eq(invites.teamId, id));';
const EITHER = 'const either = (own, id) => (own ? eq(invites.code, id) : eq(invites.key, id));';
const TESTS = Array.from({ length: 6 }, (_, index) => `other.a${String(index)}`);

typescriptRuleTester().run('no-unordered-query: a filter with a condition', rule, {
  valid: [
    ...[
      'n ? eq(invites.code, id) : eq(invites.key, id)',
      'n ? eq(invites.code, id) : and(eq(invites.code, id), isNull(invites.email))',
      'and(eq(invites.code, id), n ? eq(invites.slot, n) : undefined)',
      'and(eq(invites.code, id), n && eq(invites.slot, n))',
      'and(eq(invites.teamId, id), n ? eq(invites.slot, n) : eq(invites.slot, 1))',
      'n ? eq(invites.code, id) : other ? eq(invites.key, id) : inArray(invites.key, [1])',
      'and(n ? eq(invites.teamId, id) : eq(invites.code, id), n ? eq(invites.slot, n) : undefined)',
      'and(...(n ? [eq(invites.code, id)] : [eq(invites.key, id)]))',
      'and(eq(invites.code, id), ...(n ? [eq(invites.slot, n)] : []))',
      'eq(invites.code, n ? id : other)',
      'eq(invites.code, id ?? other)',
      `and(eq(invites.code, id), ${TESTS.map((test) => `${test} && eq(invites.slot, 1)`).join()})`,
    ].map(invite),
    helped([EITHER, 'either(n, id)']),
    helped(['const own = other ? eq(invites.code, 1) : eq(invites.key, 1);', 'own']),
    query(TABLES, 'db.query.invites.findMany({ where: n ? { id } : { id: 4, n }, limit: 1 })'),
  ],
  invalid: [
    ...[
      'n ? eq(invites.code, id) : undefined',
      'n && eq(invites.code, id)',
      'n || eq(invites.code, id)',
      'n ? eq(invites.code, id) : eq(invites.teamId, id)',
      'n ? eq(invites.teamId, id) : eq(invites.code, id)',
      'and(eq(invites.teamId, id), n ? eq(invites.slot, n) : isNull(invites.slot))',
      'and(eq(invites.teamId, id), n && eq(invites.slot, n))',
      'and(n ? eq(invites.teamId, id) : eq(invites.code, id), n ? undefined : eq(invites.slot, n))',
      'and(...(n ? [eq(invites.code, id)] : []))',
      'and(...(n && [eq(invites.code, id)]))',
      'eq(invites.code, n ? id : invites.email)',
      'eq(invites.code, n ?? invites.email)',
      `and(eq(invites.teamId, id), ${TESTS.map((test) => `${test} ? eq(invites.slot, 1) : undefined`).join()})`,
      `and(${TESTS.map((test) => `${test} ? undefined : eq(invites.email, 1)`).join()}, n ? eq(invites.code, id) : eq(invites.key, n))`,
    ].map(invite),
    helped([PICKED, 'picked(n, id)']),
    helped([PICKED, 'and(picked(true, id), picked(false, id))']),
    query(TABLES, 'db.query.invites.findMany({ where: n ? { id } : { n }, limit: 1 })'),
  ].map(many),
});

const FLAGS = `${TABLES}
const plans = pgTable('plans', { team: text('team'), isMain: boolean('is_main') },
  (t) => [uniqueIndex('main_plan').on(t.team).where(sql\`\${t.isMain}\`)]);`;
const plan = (filter: string) => query(FLAGS, on('plans', filter));

typescriptRuleTester().run('no-unordered-query: a boolean column by itself', rule, {
  valid: [plan('and(eq(plans.team, id), plans.isMain)')],
  invalid: [
    plan('plans.isMain'),
    plan('and(eq(plans.team, id), other.isMain)'),
    plan('and(eq(plans.team, id), plans[n])'),
    plan('and(eq(plans.team, id), not(plans.isMain))'),
    plan('and(eq(plans.team, id), isMain)'),
  ].map(many),
});

const grouped = (table: string, rest: string) =>
  query(TABLES, `db.select({ id: teams.id }).from(${table})${rest}.limit(1)`);
const JOINED = '.leftJoin(invites, eq(invites.teamId, teams.id))';

typescriptRuleTester().run('no-unordered-query: groups of one value', rule, {
  valid: [
    grouped('teams', `${JOINED}.where(eq(teams.id, id)).groupBy(teams.id)`),
    grouped('teams', `${JOINED}.where(eq(teams.id, id)).groupBy(teams.id, teams.name)`),
    grouped('teams', `${JOINED}.where(eq(invites.teamId, id)).groupBy(invites.teamId)`),
    grouped('invites', '.where(eq(invites.teamId, id)).groupBy(invites.teamId)'),
    grouped('teams', '.innerJoin(invites, eq(invites.email, id)).groupBy(invites.email)'),
    grouped('teams', '.innerJoin(invites, eq(invites.code, id)).groupBy(invites.code)'),
  ],
  invalid: [
    grouped('teams', `${JOINED}.where(eq(teams.id, id)).groupBy()`),
    grouped('teams', `${JOINED}.where(eq(teams.id, id)).groupBy(teams.id, invites.slot)`),
    grouped('teams', `${JOINED}.where(eq(teams.id, id)).groupBy(other.id)`),
    grouped('teams', `${JOINED}.where(eq(teams.id, id)).groupBy(teams[n])`),
    grouped('teams', `${JOINED}.where(eq(teams.id, id)).groupBy(sql\`1\`)`),
    grouped('invites', '.where(eq(invites.teamId, id)).groupBy(invites.slot)'),
    grouped('invites', '.where(isNull(invites.slot)).groupBy(invites.slot)'),
    grouped('teams', '.leftJoin(invites, eq(invites.email, id)).groupBy(invites.email)'),
    grouped('teams', '.leftJoin(invites, eq(invites.code, id)).groupBy(invites.code)'),
    grouped(
      'teams',
      '.leftJoin(invites, and(eq(invites.teamId, teams.id), eq(invites.slot, 1))).groupBy(invites.slot)',
    ),
  ].map(many),
});

const taken = ([taking, filter]: readonly [string, string]) =>
  query(`${TABLES}\n${taking}`, on('invites', filter));

typescriptRuleTester().run('no-unordered-query: a column taken out of its table', rule, {
  valid: [
    taken(['const { code } = invites;', 'eq(code, id)']),
    taken(['const { code: wanted } = invites;', 'and(eq(wanted, id), isNull(invites.slot))']),
    taken(['const { teamId, slot } = invites;', 'and(eq(teamId, id), eq(slot, n))']),
  ],
  invalid: [
    taken(['const { email } = invites;', 'eq(email, id)']),
    taken(['const { email } = invites;', 'eq(invites.code, email)']),
    taken(['const { code } = teams;', 'eq(code, id)']),
    taken(['const { ...code } = invites;', 'eq(code, id)']),
    taken(['let code;', 'eq(code, id)']),
    query(
      TABLES,
      'db.query.invites.findMany({ where: ({ slug }, { eq }) => eq(slug, id), limit: 1 })',
    ),
    query(
      `${TABLES}\nconst { id: key } = other;`,
      'db.query.invites.findMany({ where: eq(invites.slug, key), limit: 1 })',
    ),
  ].map(many),
});
