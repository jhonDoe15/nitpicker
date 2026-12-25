import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { describe, expect, it } from 'vitest';
import { typescriptRuleTester } from '../../../test-support/rule-tester.mts';
import { probed } from '../../test-support/probe-calls.mts';
import type { Context } from '../../../rules/security/security-values.mts';
import { hermeticFix } from '../hermetic-git-fix.mts';
import { processTimeoutFix } from '../process-timeout-fix.mts';
import { execFileFix } from '../shell-command-fix.mts';
import { rule as noShell } from '../../../rules/guards/no-shell-string-command.mts';
import { rule as containerPause } from '../../../rules/test-runtime/lifecycle/container-pause-requires-finally-unpause.mts';

const tester = typescriptRuleTester();

function onCall<Result>(
  code: string,
  probe: (context: Context, node: TSESTree.CallExpression) => Result,
): (Result | undefined)[] {
  return probed({ code, selector: 'CallExpression:exit' }, (context, node) =>
    node.type === AST_NODE_TYPES.CallExpression ? probe(context, node) : undefined,
  );
}
const filename = '/repo/tests/integration/processes.test.ts';
const lines = (...parts: string[]) => parts.join('\n');
const paused = lines(
  "import { withPausedContainer } from './containers';",
  'await container.pause();',
  'await ready;',
  'await container.unpause();',
);

tester.run('container-pause-requires-finally-unpause: awaited values', containerPause, {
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

describe('fixes that are not offered', () => {
  it.each([
    "spawnSync('ls', 'x');",
    "spawnSync('ls', [], {}, 4);",
    'spawnSync(...command);',
    'spawnSync();',
    "spawnSync('ls', { timeout: 5 });",
  ])('adds no timeout to %s', (code) => {
    const plans = onCall(code, (context, node) =>
      processTimeoutFix(context.sourceCode, node, {
        method: 'spawnSync',
        timeout: 5,
        optionsNode: undefined,
      }),
    );
    expect(plans).toStrictEqual([undefined]);
  });

  it.each(['execSync();', 'execSync(command, options, 3);'])(
    'adds no timeout to the shell call %s',
    (code) => {
      const plans = onCall(code, (context, node) =>
        processTimeoutFix(context.sourceCode, node, {
          method: 'execSync',
          timeout: 5,
          optionsNode: undefined,
        }),
      );
      expect(plans).toStrictEqual([undefined]);
    },
  );

  it.each(['cp["execSync"](`git log ${name}`);', 'execSync(/* keep */ `git log ${name}`);'])(
    'keeps the shell string of %s',
    (code) => {
      const plans = onCall(code, (context, node) =>
        execFileFix(context.sourceCode, node, 'execSync'),
      );
      expect(plans).toStrictEqual([undefined]);
    },
  );

  it('adds nothing to an environment that already isolates git', () => {
    const env = "{ env: { GIT_CONFIG_GLOBAL: 'x', GIT_CONFIG_NOSYSTEM: '1' } }";
    const plans = onCall(`run(${env});`, (context, node) =>
      hermeticFix(context.sourceCode, node.arguments[0]),
    );
    expect(plans).toStrictEqual([undefined]);
  });
});

const literalHole = ['$', "{'x'}"].join('');
const imports = "import { execSync, execFileSync } from 'node:child_process';";
const command = `${imports} execSync(\`git log ${literalHole}\`);`;

typescriptRuleTester().run('no-shell-string-command: literal placeholders', noShell, {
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
