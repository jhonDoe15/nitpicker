import { rule as ioInLoop } from '../../../../../rules/loops/no-io-in-loop.mts';
import { ormProject } from '../../../../../test-support/projects/orm-project.mts';

const project = ormProject('write-suggestion');
const HEADER = [
  "import { Repository } from 'typeorm';",
  "import { User } from './entities';",
  'declare const repo: Repository<User>;',
  'declare const ids: number[];',
  '',
].join('\n');
const LOOP = 'for (const id of ids) {\n    await repo.delete(id);\n  }';

const taken = (base: string) =>
  Array.from({ length: 50 }, (_, index) =>
    index === 0 ? base : `${base}${String(index + 1)}`,
  ).join(', ');

const declined = (code: string) => ({
  ...project.typed(code),
  errors: [{ messageId: 'query' }],
});

project.tester.run('no-io-in-loop batched delete declined', ioInLoop, {
  valid: [],
  invalid: [
    declined(`${HEADER}declare const In: number;\nexport async function run() {\n  ${LOOP}\n}\n`),
    declined(`${HEADER}export async function run(${taken('part')}) {\n  ${LOOP}\n}\n`),
    declined(
      `${HEADER}declare const users: { name: string }[];\nexport async function run(${taken('part')}) {\n  for (const user of users) {\n    await repo.insert(user);\n  }\n}\n`,
    ),
  ],
});
