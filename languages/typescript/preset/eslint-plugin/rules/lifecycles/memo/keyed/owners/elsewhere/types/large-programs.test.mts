import { typedIoProject } from '../../../../../../../test-support/projects/typed-io-project.mts';
import { inClass } from '../../../../../../../test-support/promises/kept-promise-cases.mts';
import { rule } from '../../../../no-cached-rejection.mts';

const MANY = 301;
const NUMBERS = Array.from({ length: MANY }, (_, index) => String(index));
const CLASS = inClass('private readonly users', 'users');
const LARGE_TYPE = NUMBERS.map((each) => `row${each}: { size${each}: string }`).join('; ');

const { tester, typed } = typedIoProject(
  'large-programs',
  `declare function rowsOf(value: unknown): { ${LARGE_TYPE} };`,
  {
    'creating-1.ts': "import { Users } from './case-1';\nexport const rows = rowsOf(new Users());",
    'creating-2.ts':
      "import { Users } from './case-2';\nexport const yard = { moor() { return new Users(); } };\nexport const once = (id: string) => yard.moor().load(id);",
    ...Object.fromEntries(
      NUMBERS.map((each) => [`mentions-${each}.ts`, `export const text = 'moor ${each}';`]),
    ),
  },
);

const errors = [{ messageId: 'keptPerKey' }];

tester.run('no-cached-rejection in large programs', rule, {
  valid: [],
  invalid: [
    { ...typed(CLASS), name: 'a result of more types than are read is lasting', errors },
    { ...typed(CLASS), name: 'a member name in more files than are read is lasting', errors },
  ],
});
