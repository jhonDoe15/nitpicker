import { copyFileSync, readdirSync, readFileSync } from 'node:fs';
import path from 'node:path';
import { typedTsProject } from '../../../test-support/projects/typed-ts-project.mts';
import { rule } from '../unbounded-fan-out.mts';

const CASES = path.resolve(
  import.meta.dirname,
  '../../../../../../../engine/tests/fixtures/typescript-typed-fan-out/project/f01/src',
);

const { tester, write } = typedTsProject('nitpicker-fan-out-depth-', {
  lib: ['ES2022', 'DOM'],
  prepare: (root) => {
    for (const name of readdirSync(CASES).filter((file) => !file.startsWith('case-'))) {
      copyFileSync(path.join(CASES, name), path.join(root, 'src', name));
    }
  },
});

function written(name: string) {
  const code = readFileSync(path.join(CASES, `case-${name}.ts`), 'utf8');
  return { name, filename: write(code, 'ts'), code };
}

function starts(operation: string, via: string) {
  const data = {
    combinator: 'Promise.all',
    operation,
    via,
    collection: 'addresses',
    target: 'remote service',
  };
  return { messageId: 'unbounded', data };
}

tester.run('unbounded-fan-out follows helpers up to three calls deep', rule, {
  valid: [written('four-calls-deep'), written('waits-for-a-turn'), written('fields-of-a-form')],
  invalid: [
    { ...written('three-calls-deep'), errors: [starts('third()', ' (which calls `fetch()`)')] },
    {
      ...written('in-this-file-and-another'),
      errors: [starts('fetch()', ''), starts('sendMail()', ' (which calls `fetch()`)')],
    },
  ],
});
