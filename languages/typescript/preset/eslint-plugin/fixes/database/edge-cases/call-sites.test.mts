import { AST_NODE_TYPES } from '@typescript-eslint/utils';
import { describe, expect, it } from 'vitest';
import { probed } from '../../test-support/probe-calls.mts';
import { moduleScope, SEQUELIZE } from '../../../rules/database/orm/orm-modules.mts';
import { boundFamily, optionsFamily } from '../orm-call-sites.mts';
import { constructionFix, factoryFix, propertyFix } from '../query-logging-fix.mts';

const SEQUELIZE_IMPORT = "import { Sequelize } from 'sequelize';\n";

function familyOfCallee(code: string) {
  return probed({ code, selector: 'CallExpression:exit' }, (context, node) =>
    node.type === AST_NODE_TYPES.CallExpression
      ? boundFamily(moduleScope(context), node.callee)
      : undefined,
  ).at(-1);
}

function familyOfOptions(code: string) {
  return probed({ code, selector: 'ObjectExpression' }, (context, node) =>
    node.type === AST_NODE_TYPES.ObjectExpression
      ? optionsFamily(moduleScope(context), node)
      : undefined,
  )[0];
}

describe('the ORM a callee belongs to', () => {
  it.each([
    '(() => 1)();',
    'unknown();',
    "import Sequelize from 'sequelize'; Sequelize();",
    "const { [key]: Sequelize } = require('sequelize'); Sequelize();",
    "import { Sequelize } from './own.mts'; Sequelize();",
    "import { PrismaClient } from 'prisma-like'; PrismaClient();",
  ])('is unknown for %s', (code) => {
    expect(familyOfCallee(code)).toBeUndefined();
  });

  it('is found for an imported constructor', () => {
    expect(familyOfCallee(`${SEQUELIZE_IMPORT}Sequelize();`)).toBe(SEQUELIZE);
  });
});

describe('the ORM an options object configures', () => {
  it.each([
    `${SEQUELIZE_IMPORT}({ logging: true })();`,
    `${SEQUELIZE_IMPORT}class A { constructor() { super({ logging: true }); } }`,
    `${SEQUELIZE_IMPORT}super({ logging: true });`,
    `${SEQUELIZE_IMPORT}const options = { logging: true };`,
  ])('is unknown for %s', (code) => {
    expect(familyOfOptions(code)).toBeUndefined();
  });

  it('is the superclass of a super call', () => {
    const code = `${SEQUELIZE_IMPORT}class A extends Sequelize { constructor() { super({}); } }`;
    expect(familyOfOptions(code)).toBe(SEQUELIZE);
  });
});

describe('query logging fixes that are not offered', () => {
  it.each([
    `${SEQUELIZE_IMPORT}new Sequelize(url, { host: 1 });`,
    `${SEQUELIZE_IMPORT}new Sequelize(url, { ['lo' + 'g']: true });`,
    'const options = { logging: true };',
  ])('leaves the property of %s', (code) => {
    const plans = probed({ code, selector: 'Property' }, (context, node) =>
      node.type === AST_NODE_TYPES.Property ? propertyFix(moduleScope(context), node) : undefined,
    );
    expect(plans).toStrictEqual([undefined]);
  });

  it.each([
    `${SEQUELIZE_IMPORT}new Sequelize(url, { ...base });`,
    `${SEQUELIZE_IMPORT}new Sequelize(url, user);`,
    `${SEQUELIZE_IMPORT}new Sequelize(other);`,
    `${SEQUELIZE_IMPORT}new Sequelize();`,
    'new Client(url);',
    `${SEQUELIZE_IMPORT}Sequelize(url);`,
  ])('leaves the construction %s', (code) => {
    const selector = ':matches(CallExpression, NewExpression)';
    const plans = probed({ code, selector }, (context, node) =>
      node.type === AST_NODE_TYPES.NewExpression || node.type === AST_NODE_TYPES.CallExpression
        ? constructionFix(moduleScope(context), node)
        : undefined,
    );
    expect(plans).toStrictEqual([undefined]);
  });

  it.each([
    `import { SequelizeModule } from '@nestjs/sequelize';\nSequelizeModule.forRootAsync({ useFactory: () => ({ ...base }) });`,
    `${SEQUELIZE_IMPORT}const options = { ...base };`,
  ])('leaves the factory result of %s', (code) => {
    const plans = probed({ code, selector: 'ObjectExpression' }, (context, node) =>
      node.type === AST_NODE_TYPES.ObjectExpression
        ? factoryFix(moduleScope(context), node)
        : undefined,
    );
    expect(plans.at(-1)).toBeUndefined();
  });
});
