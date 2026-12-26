import { typescriptRuleTester } from '../../../test-support/rule-tester.mts';

const tester = typescriptRuleTester();

const filename = '/repo/tests/integration/processes.test.ts';
const lines = (...parts: string[]) => parts.join('\n');
const paused = lines(
  "import { withPausedContainer } from './containers';",
  'await container.pause();',
  'await ready;',
  'await container.unpause();',
);

tester.run('container-pause-requires-finally-unpause: awaited values', {
  valid: [],
  invalid: [
    {
      filename,
      code: lines(
        "import { withPausedContainer } from './containers';",
        'await container.pause(); await ready; await container.unpause();',
      ),
      errors: [{ messageId: 'unguardedPause' }],
      output: lines(
        "import { withPausedContainer } from './containers';",
        'await withPausedContainer(container, async () => {',
        'await ready;',
        '});',
      ),
    },
    {
      filename,
      code: paused,
      errors: [{ messageId: 'unguardedPause' }],
      output: lines(
        "import { withPausedContainer } from './containers';",
        'await withPausedContainer(container, async () => {',
        'await ready;',
        '});',
      ),
    },
  ],
});

const literalHole = ['$', "{'x'}"].join('');
const imports = "import { execSync, execFileSync } from 'node:child_process';";
const command = `${imports} execSync(\`git log ${literalHole}\`);`;

typescriptRuleTester().run('no-shell-string-command: literal placeholders', {
  valid: [],
  invalid: [
    {
      code: command,
      errors: [
        {
          messageId: 'shellString',
          suggestions: [
            {
              messageId: 'useExecFile',
              output: `${imports} execFileSync('git', ['log', 'x']);`,
            },
          ],
        },
      ],
    },
  ],
});
