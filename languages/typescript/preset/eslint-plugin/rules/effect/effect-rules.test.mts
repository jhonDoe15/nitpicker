import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterAll } from 'vitest';
import { cases, typescriptRuleTester } from '../../test-support/rule-tester.mts';
import {
  effectNoServiceConstructorImportsRule,
  rule as noServiceConstructorImports,
} from './effect-no-service-constructor-imports.mts';
import { effectPreferMatchRule, rule as preferMatch } from './effect-prefer-match.mts';

const ruleTester = typescriptRuleTester();
const EFFECT = { validation: ['effect'], logger: [] };
const NONE = { validation: [], logger: [] };

ruleTester.run(
  'effect-prefer-match',
  effectPreferMatchRule(EFFECT),
  {
    valid: cases([
      'const label = status === "a" ? "A" : "B";',
      'const label = status === "a" ? "A" : kind === "b" ? "B" : "C";',
      'const label = Match.value(status).pipe(Match.when("a", () => "A"), Match.orElse(() => "B"));',
      'const label = a > 1 ? "A" : a > 0 ? "B" : "C";',
      'const label = left === right ? "A" : left === "b" ? "B" : "C";',
    ]),
    invalid: [
      {
        code: 'const label = status === "a" ? "A" : status === "b" ? "B" : "C";',
        errors: [{ messageId: 'preferMatch', data: { subject: 'status' } }],
      },
      {
        code: 'const label = 1 === user.level ? "A" : user.level === 2 ? "B" : user.level === 3 ? "C" : "D";',
        errors: [{ messageId: 'preferMatch', data: { subject: 'user.level' } }],
      },
    ],
  },
  { libraries: EFFECT },
);

ruleTester.run(
  'effect-prefer-match outside Effect projects',
  effectPreferMatchRule(NONE),
  {
    valid: cases(['const label = status === "a" ? "A" : status === "b" ? "B" : "C";']),
    invalid: [],
  },
  { libraries: NONE },
);

const root = mkdtempSync(path.join(tmpdir(), 'nitpicker-effect-services-'));
afterAll(() => {
  rmSync(root, { recursive: true, force: true });
});
mkdirSync(path.join(root, 'src', 'users'), { recursive: true });
writeFileSync(
  path.join(root, 'src', 'users', 'repo.ts'),
  [
    "import { Context, Effect, Layer } from 'effect';",
    "export class UserRepo extends Context.Tag('UserRepo')<UserRepo, { find: () => Effect.Effect<void> }>() {}",
    'export const makeUserRepo = Effect.succeed({ find: () => Effect.void });',
    'export const UserRepoLive = Layer.effect(UserRepo, makeUserRepo);',
    'export const makeId = () => crypto.randomUUID();',
  ].join('\n'),
);
writeFileSync(path.join(root, 'src', 'empty.ts'), '');
writeFileSync(
  path.join(root, 'src', 'ids.ts'),
  'export const makeSlug = (text: string) => text;\n',
);
const caller = path.join(root, 'src', 'app.ts');

ruleTester.run(
  'effect-no-service-constructor-imports',
  effectNoServiceConstructorImportsRule(EFFECT),
  {
    valid: [
      { code: "import { UserRepo, UserRepoLive, makeId } from './users/repo';", filename: caller },
      { code: "import { makeSlug } from './ids';", filename: caller },
      { code: "import type { makeUserRepo } from './users/repo';", filename: caller },
      { code: "import { makeUserRepo } from './users/missing';", filename: caller },
      { code: "import { makeEmpty } from './empty';", filename: caller },
      { code: "import makeUserRepo from './users/repo';", filename: caller },
      { code: "import { type makeUserRepo } from './users/repo';", filename: caller },
      { code: "import { 'make-user-repo' as makeRepo } from './users/repo';", filename: caller },
      {
        code: "import { makeUserRepo } from './users/repo';",
        filename: path.join(root, 'src', 'app.test.ts'),
      },
    ],
    invalid: [
      {
        code: "import { UserRepo, makeUserRepo } from './users/repo.js';",
        filename: caller,
        errors: [
          {
            messageId: 'serviceConstructorImport',
            data: { name: 'makeUserRepo', capability: 'UserRepo', source: './users/repo.js' },
          },
        ],
      },
    ],
  },
  { libraries: EFFECT },
);

ruleTester.run(
  'effect-no-service-constructor-imports outside Effect projects',
  effectNoServiceConstructorImportsRule(NONE),
  {
    valid: [{ code: "import { makeUserRepo } from './users/repo';", filename: caller }],
    invalid: [],
  },
  { libraries: NONE },
);

ruleTester.run('effect-prefer-match with the libraries of the run', preferMatch, {
  valid: ['const label = status === "a" ? "A" : status === "b" ? "B" : "C";'],
  invalid: [],
});

ruleTester.run(
  'effect-no-service-constructor-imports with the libraries of the run',
  noServiceConstructorImports,
  { valid: ["import { makeUserRepo } from './users/repo';"], invalid: [] },
);
