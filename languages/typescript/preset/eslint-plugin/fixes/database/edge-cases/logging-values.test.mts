import { typescriptRuleTester } from '../../../test-support/rule-tester.mts';
import { rule } from '../../../rules/database/no-orm-query-logging.mts';

const TYPEORM = 'import { DataSource } from "typeorm";';
const SEQUELIZE = 'import { Sequelize } from "sequelize";';
const PRISMA = 'import { PrismaClient } from "@prisma/client";';

const report = (form: string) => ({ messageId: 'queryLogging', data: { form } });
const typeorm = (options: string) =>
  `${TYPEORM} export const db = new DataSource({ type: "postgres", ${options} });`;
const sequelize = (options: string) =>
  `${SEQUELIZE} export const db = new Sequelize(url, { ${options} });`;
const prisma = (options: string) =>
  `${PRISMA} export const prisma = new PrismaClient({ ${options} });`;
const declined = (code: string, form: string) => ({ code, errors: [report(form)] });

typescriptRuleTester().run('no-orm-query-logging: logging values that have no safe rewrite', rule, {
  valid: [],
  invalid: [
    declined(typeorm('logging: ["query", , "error"]'), 'logging'),
    declined(prisma('log: ["query", , "warn"]'), 'log'),
    declined(sequelize('logging: console[method]'), 'logging'),
    declined(sequelize('logging: (first, second) => console.log(first)'), 'logging'),
    declined(sequelize('logging: async (sql) => console.log(sql)'), 'logging'),
    declined(sequelize('logging: (sql) => { console.log(sql); count(); }'), 'logging'),
    declined(sequelize('logging: (sql) => console.log(sql, 1)'), 'logging'),
    declined(sequelize('logging: (sql) => console.log("x")'), 'logging'),
    declined(sequelize('logging: () => console.log(sql)'), 'logging'),
  ],
});
