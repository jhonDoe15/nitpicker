import path from 'node:path';
import ts from 'typescript';
import { afterAll, describe, expect, it } from 'vitest';
import { typescriptRuleTester } from '../../test-support/rule-tester.mts';
import { displayedLibrary } from './container-apis.mts';
import { rule } from './no-service-locator.mts';
import { MAIL, createLocatorProject, lookup, wrapper } from './test-support/locator-project.mts';

const { write, tester, typed, remove } = createLocatorProject();
afterAll(remove);

const HEADER = "import { container } from 'tsyringe';\nimport { Mailer } from '../mailer';";
const EDGES = 'src/shared/edges.ts';
const FILE = 'src/shared/edges.ts';
const from = (name: string) => `import { ${name} } from '../shared/edges';`;

write(
  EDGES,
  [
    HEADER,
    'export const bound = (token: string) => (container.resolve!)(token);',
    'export function destructured(token: string) { const { resolve } = container; return resolve.call(container, token); }',
    'export class Needy { constructor(token: string); constructor(token: unknown) { container.resolve(token); } }',
    'export class Quiet { readonly ready = true; }',
    'export function build() { return new Quiet; }',
    'export const again: (token: string) => Mailer = again;',
    'export const rename = (token: string) => container.resolve<Mailer>(token);',
    '',
  ].join('\n'),
);
write(
  'outside/helper.ts',
  "import { container } from 'tsyringe';\nexport const outsider = (token: string) => container.resolve(token);\n",
);

tester.run('no-service-locator on helpers written in unusual ways', rule, {
  valid: [
    typed('declare const anything: any; anything.get("mailer");'),
    typed('declare const mapped: Record<"get", (token: string) => void>; mapped.get("mailer");'),
    typed(
      'declare const mapped: Record<"toFactory", (make: () => void) => void>; mapped.toFactory(() => 1);',
    ),
    typed(
      `${HEADER}\ndeclare const key: "resolve"; export const { [key]: chosen } = { resolve: 1 };`,
    ),
    typed(`${from('build')}\nexport const made = build();`),
    typed(`${from('again')}\nexport const made = again('mailer');`),
    typed(
      `${HEADER}\ndeclare const fast: boolean; declare const other: () => Mailer;\ncontainer.register('a', { useFactory: fast ? () => container.resolve(Mailer) : other });`,
    ),
  ],
  invalid: [
    typed(`${from('bound')}\nexport const made = bound('mailer');`, wrapper('bound', MAIL, FILE)),
    typed(
      `${from('destructured')}\nexport const made = destructured('mailer');`,
      wrapper('destructured', MAIL, FILE),
    ),
    typed(
      `${from('Needy')}\nexport const made = new Needy('mailer');`,
      wrapper('Needy', MAIL, FILE),
    ),
    typed(
      `${HEADER}\ndeclare const builder: any; builder.toFactory(() => container.resolve(Mailer));`,
      lookup(MAIL),
    ),
    typed(
      `${HEADER}\ndeclare const local: { toFactory(make: () => unknown): void }; local.toFactory(() => container.resolve(Mailer));`,
      lookup(MAIL),
    ),
    typed(
      `${HEADER}\ndeclare const key: string; export const table = { [key]: () => container.resolve(Mailer) };`,
      lookup(MAIL),
    ),
    typed(
      "import di = require('tsyringe');\nexport const made = di.container.resolve('a');",
      lookup(MAIL),
    ),
    typed(
      `namespace Space { export const value = 1; }\nimport alias = Space.value;\n${HEADER}\nexport const made = [alias, container.resolve(Mailer)];`,
      lookup(MAIL),
    ),
  ],
});

const nested = write(
  'nested/tsconfig.json',
  JSON.stringify({ extends: '../tsconfig.json', include: ['src'] }),
);
const caller = write(
  'nested/src/caller.ts',
  "import { outsider } from '../../outside/helper';\nexport const made = outsider('mailer');\n",
);
const root = nested.slice(0, -'/nested/tsconfig.json'.length);

typescriptRuleTester({ project: './tsconfig.json', tsconfigRootDir: `${root}/nested` }).run(
  'no-service-locator names a helper outside the project folder by its full path',
  rule,
  {
    valid: [],
    invalid: [
      {
        filename: caller,
        code: "import { outsider } from '../../outside/helper';\nexport const made = outsider('mailer');\n",
        errors: wrapper('outsider', MAIL, `${root}/outside/helper.ts`),
      },
    ],
  },
);

describe('service locator support', () => {
  it('names the declaring package when the project imports none of the packages of the api', () => {
    const api = {
      library: '@nestjs/common',
      owner: 'INestApplicationContext',
      member: 'get',
      packages: ['@nestjs/common'],
    };
    expect(displayedLibrary(api, ['tsyringe'])).toBe('@nestjs/common');
  });

  it('refuses to write a test project file outside its folder', () => {
    expect(() => write('..', '')).toThrow(new Error('.. is outside ' + root));
  });
});

const helperFile = path.join(root, FILE);
const programCase = path.join(root, 'src/shared/program-case.ts');
write(
  'src/shared/program-case.ts',
  "import { rename } from './edges';\nexport const made = rename('mailer');\n",
);

typescriptRuleTester({
  programs: [ts.createProgram([programCase], { strict: true, noEmit: true })],
}).runWithoutEngine('no-service-locator in a program made without a tsconfig', rule, {
  valid: [],
  invalid: [
    {
      filename: programCase,
      code: "import { rename } from './edges';\nexport const made = rename('mailer');\n",
      errors: wrapper('rename', MAIL, helperFile),
    },
  ],
});
