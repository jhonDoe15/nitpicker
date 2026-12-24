import { expect, it } from 'vitest';
import { rule } from './contract-infrastructure-type.mts';
import { typedProject } from './test-support/typed-project.mts';

const { write, tester, folder, root } = typedProject('nitpicker-contract-shapes-');

const PRISMA = "import type { PrismaClient } from '@prisma/client';\n";
const NEST = "import * as nest from '@nestjs/common';\nimport type { Request } from 'express';\n";
const USERS = `${PRISMA}export declare function users(db: PrismaClient): void;\n`;

write('node_modules/@types/scope__db/index.d.ts', 'export declare class Client {}\n');
write('src/generated/prisma/schema.prisma', 'model A {}\n');
write('src/generated/prisma/notes.d.ts', 'export declare class PrismaClient {}\n');
write(
  'prisma/schema/split.prisma',
  'generator client { provider = "prisma-client" output = "../../src/split/prisma" }\n',
);
write('prisma/schema/notes.txt', 'generator client {}\n');
write('src/split/prisma/models/users.d.ts', 'export declare class PrismaClient {}\n');
write(
  'prisma/schema.prisma',
  'generator other { provider = "zod" output = "../src/zod" }\ngenerator bare { provider = "prisma-client" }\n',
);

const KEYED =
  "/** @param {import('@prisma/client').PrismaClient} db */\nfunction run(db) {}\nexport function jobs() {}\njobs['run'] = run;";
const PRIVATE = `${PRISMA}export class Users { #find(db: PrismaClient): void { void db; } list(): void {} }`;

type Member = [member: string, type: string];

function feature(index: string, siblings: Record<string, string> = {}, file = 'index.ts') {
  const name = folder('s');
  for (const [sibling, content] of Object.entries(siblings)) {
    write(`src/main/features/${name}/${sibling}`, content);
  }
  return { name, filename: write(`src/main/features/${name}/${file}`, index), code: index };
}

const valid = (index: string, siblings?: Record<string, string>) => {
  const { filename, code } = feature(index, siblings);
  return { filename, code };
};

function invalid(index: string, leaks: Member[], siblings?: Record<string, string>, file?: string) {
  const { name, filename, code } = feature(index, siblings, file);
  const errors = leaks.map(([member, type]) => ({
    messageId: 'persistence',
    data: { member, type, package: '@prisma/client', feature: name },
  }));
  return { filename, code, errors };
}

it('keeps a test file inside the project folder', () => {
  expect(() => write('../outside.ts', '')).toThrow(`../outside.ts is outside ${root}`);
});

tester.run('contract-infrastructure-type export shapes', rule, {
  valid: [
    valid(PRIVATE),
    valid('export declare const flags: Record<"on" | "off", () => void>;'),
    valid(
      `${NEST}declare function Bare(target: object): void;\n@Bare @Missing() export class A { list(): void {} }`,
    ),
    valid('const local = 1;\n'),
    valid("export * from './missing';"),
    valid('export enum Color { Red }\nexport const { length } = "abc";'),
    valid("import type { Client } from 'scope__db';\nexport declare function f(c: Client): void;"),
    valid(
      "import type { PrismaClient } from '../../../generated/prisma/notes';\nexport declare function f(db: PrismaClient): void;",
    ),
    valid(
      `${NEST}function Local(): ClassDecorator { return () => {}; }\n@Local() @nest.Controller() export class A { list(request: Request): string[] { return [String(request.body)]; } }`,
    ),
  ],
  invalid: [
    invalid(KEYED, [['jobs.run', 'PrismaClient']], {}, 'index.js'),
    invalid(
      "import type { PrismaClient } from '../../../split/prisma/models/users';\nexport declare function f(db: PrismaClient): void;",
      [['f', 'PrismaClient']],
    ),
    invalid("export * as api from './api';", [['api.users', 'PrismaClient']], {
      'api.ts': `export * as self from './api';\n${USERS}`,
    }),
    invalid(`${PRISMA}export default function (db: PrismaClient): void {}`, [
      ['default', 'PrismaClient'],
    ]),
    invalid(
      `${PRISMA}declare const repository: { find(db: PrismaClient): void };\nexport const { find } = repository;`,
      [['find', 'PrismaClient']],
    ),
    invalid("export * as api from './api';", [['api.users', 'PrismaClient']], { 'api.ts': USERS }),
    invalid(
      `${PRISMA}export declare function f(db: PrismaClient): void;\nexport { f as "other name" };`,
      [
        ['f', 'PrismaClient'],
        ['other name', 'PrismaClient'],
      ],
    ),
    invalid(`${PRISMA}export declare const db: PrismaClient | null;`, [['db', 'PrismaClient']]),
    invalid(
      `${PRISMA}export namespace ops { export declare function run(db: PrismaClient): void; }`,
      [['ops.run', 'PrismaClient']],
    ),
  ],
});
