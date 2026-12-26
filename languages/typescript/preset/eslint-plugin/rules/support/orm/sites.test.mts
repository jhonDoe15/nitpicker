import type { TSESLint, TSESTree } from '@typescript-eslint/utils';
import { typescriptRuleTester } from '../../../test-support/rule-tester.mts';
import type { OrmKind } from './chains.mts';
import { ormSite } from './sites.mts';

const ALL = ['drizzle', 'kysely', 'mikro', 'prisma', 'sequelize', 'typeorm', 'knex'];

const rule: TSESLint.RuleModule<'site'> = {
  meta: { type: 'problem', schema: [], messages: { site: '{{site}}' } },
  create(context) {
    function probe(node: TSESTree.CallExpression, kind: OrmKind) {
      const [argument] = node.arguments;
      const site = argument === undefined ? undefined : ormSite(argument, kind, ALL);
      const text = site === undefined ? 'none' : `${site.orm}:${site.table ?? '?'}`;
      context.report({ node, messageId: 'site', data: { site: text } });
    }
    return {
      'CallExpression[callee.name="reads"]'(node: TSESTree.CallExpression) {
        probe(node, 'read');
      },
      'CallExpression[callee.name="writes"]'(node: TSESTree.CallExpression) {
        probe(node, 'write');
      },
    };
  },
};

function found(code: string, site: string) {
  return { code, errors: [{ messageId: 'site' as const, data: { site } }] };
}

function reads(expression: string, site: string) {
  return found(`reads(${expression});`, site);
}

function writes(expression: string, site: string) {
  return found(`writes(${expression});`, site);
}

const BUILDER_TABLES = {
  writes: {
    'userRepo.createQueryBuilder().delete().execute()': 'typeorm:user',
    'userRepo.createQueryBuilder().update({ name }).execute()': 'typeorm:user',
    'userRepo.createQueryBuilder().delete().from(tables[key]).execute()': 'typeorm:?',
    'userRepo.createQueryBuilder().delete().from(Order).execute()': 'typeorm:order',
    'userRepo.createQueryBuilder().update(tables[key]).execute()': 'typeorm:?',
    'repos[name].createQueryBuilder().delete().execute()': 'typeorm:?',
    'userRepo.createQueryBuilder().update(makeValues()).execute()': 'typeorm:user',
    'source.createQueryBuilder().insert().into("users").values(row).execute()': 'typeorm:user',
    'source.createQueryBuilder().update("orders").set(row).execute()': 'typeorm:order',
    'knex("users").insert(row)': 'knex:user',
  },
  reads: {
    'userRepo.createQueryBuilder("u").getMany()': 'typeorm:user',
    'db.select().from(tables[key])': 'drizzle:?',
    'source.createQueryBuilder().from("users", "u").getMany()': 'typeorm:user',
  },
};

typescriptRuleTester().runWithoutEngine('ormSite for the table a builder names', rule, {
  valid: [],
  invalid: [
    ...Object.entries(BUILDER_TABLES.writes).map(([code, site]) => writes(code, site)),
    ...Object.entries(BUILDER_TABLES.reads).map(([code, site]) => reads(code, site)),
  ],
});

typescriptRuleTester().runWithoutEngine('ormSite for query builders', rule, {
  valid: [],
  invalid: [
    writes('db.insert(users).values(row)', 'drizzle:user'),
    writes('db.update(schema.userTable).set(row)', 'drizzle:user'),
    writes('db.delete(this.#orders)', 'drizzle:order'),
    writes('db.insert(makeTable()).values(row)', 'none'),
    writes('db.insert(schema["users"]).values(row)', 'none'),
    reads('db.select().from(users)', 'drizzle:user'),
    reads('db.select().from(schema.orders)', 'drizzle:order'),
    reads('db.select().from(schema["users"])', 'drizzle:?'),
    reads('db.select().from("users")', 'drizzle:?'),
    reads('db.select()', 'none'),
    reads('db.select().from.bind(other)', 'none'),
    reads('db.query.users.findMany()', 'drizzle:user'),
    reads('db.query.users.findMany', 'none'),
    reads('db.query.users.count()', 'none'),
    reads('db.query().users.findFirst()', 'none'),
    writes('this.userRepository.createQueryBuilder().delete().execute()', 'typeorm:user'),
    writes('createQueryBuilder().delete().from(User).execute()', 'typeorm:user'),
    writes('createQueryBuilder().delete().execute()', 'typeorm:?'),
    writes('source.createQueryBuilder(user).update().execute()', 'typeorm:?'),
    writes('source.createQueryBuilder.delete().execute()', 'typeorm:?'),
    writes('source["x"].createQueryBuilder().delete().execute()', 'typeorm:?'),
    writes('this.userRepo.createQueryBuilder().delete().from().execute()', 'typeorm:user'),
    reads('source.createQueryBuilder(User, "u").getMany()', 'typeorm:user'),
    reads('source.createQueryBuilder("u").from(User, "u").getMany()', 'typeorm:user'),
    reads('source.createQueryBuilder("u").getMany()', 'none'),
    reads('source.createQueryBuilder(user).getMany()', 'none'),
    reads('this.userRepo.createQueryBuilder("u").getMany()', 'typeorm:user'),
    reads('userRepo.createQueryBuilder("u").delete().execute()', 'none'),
    writes('userRepo.createQueryBuilder("u").getMany()', 'none'),
  ],
});

typescriptRuleTester().runWithoutEngine('ormSite for model calls', rule, {
  valid: [],
  invalid: [
    writes('manager.save(new User())', 'typeorm:user'),
    writes('manager.save(makeUser())', 'typeorm:?'),
    writes('manager.save(user)', 'typeorm:?'),
    writes('manager.delete(User, id)', 'typeorm:user'),
    writes('manager.delete("users", id)', 'typeorm:user'),
    writes('manager.delete(1, id)', 'typeorm:?'),
    writes('manager.delete(new factory.User(), id)', 'typeorm:?'),
    writes('source.getRepository(User).save(row)', 'typeorm:user'),
    writes('source.getRepository("").save(row)', 'typeorm:?'),
    writes('source.getRepository().save(row)', 'typeorm:?'),
    writes('source.pick(User).save(row)', 'none'),
    writes('userDao.save(row)', 'typeorm:user'),
    writes('repository.save(row)', 'typeorm:?'),
    writes('Models[name].destroy()', 'none'),
    writes('User.destroy({ where })', 'sequelize:user'),
    writes('Array.update(row)', 'none'),
    writes('foo()()', 'none'),
    writes('this.run()', 'none'),
    writes('save()', 'none'),
    writes('"x".save()', 'none'),
    writes('load()[0]()', 'none'),
    reads('prisma.user.findMany()', 'prisma:user'),
    reads('prisma.user().findMany()', 'none'),
    reads('prisma.User.findMany()', 'none'),
    reads('User.findAll()', 'sequelize:user'),
    reads('value', 'none'),
    reads('db`select`', 'none'),
  ],
});
