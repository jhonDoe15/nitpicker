import { describe, expect, it } from 'vitest';
import { probed } from '../../test-support/probes/probe.mts';
import { typescriptRuleTester } from '../../test-support/rule-tester.mts';
import { rule as noRepositoryPerTest } from '../test-runtime/processes/no-git-repository-per-test.mts';
import { describeSubprocess, gitSubcommand, subprocessBindings } from './subprocess-calls.mts';
import { describeWrapperCall } from './node/wrapper-calls.mts';

const IMPORTS = [
  'import { spawnSync, execSync, execFileSync, ChildProcess } from "node:child_process";',
  'import { "execFileSync" as run } from "node:child_process";',
].join('\n');

const CALLS = 'CallExpression, NewExpression';

function described(calls: string) {
  const code = `${IMPORTS}\n${calls}`;
  return probed(code, CALLS, (node, probe) => {
    const bindings = subprocessBindings(probe.sourceCode.ast);
    const found = describeSubprocess(probe, node, bindings);
    return found === undefined ? undefined : [found.command, ...found.tokens];
  });
}

function wrapped(code: string) {
  return probed(`${IMPORTS}\n${code}`, 'Program > ExpressionStatement > *', (node, probe) => {
    const found = describeWrapperCall(probe, node, subprocessBindings(probe.sourceCode.ast));
    return found === undefined ? undefined : [found.command, ...found.tokens];
  });
}

describe('subprocess calls', () => {
  it('recognises a program run from the local bin folder, however the path is written', () => {
    expect(
      described(
        "spawnSync(root + '/node_modules/.bin/tsc'); spawnSync(`${root}/node_modules/.bin/eslint`);",
      ),
    ).toEqual([['package-bin'], ['package-bin']]);
  });

  it('reads no command from a path it only knows in part', () => {
    expect(described('spawnSync(`g${suffix}`, ["x"]);')).toEqual([[undefined, 'x']]);
  });

  it('reads the current Node executable and a renamed import', () => {
    expect(described('spawnSync(process.execPath, ["a.js"]); run("git", ["init"]);')).toEqual([
      ['node', 'a.js'],
      ['git', 'init'],
    ]);
  });

  it('ignores a construction and an import that starts no process', () => {
    expect(described('new ChildProcess(); ChildProcess();')).toEqual([undefined, undefined]);
  });

  it('finds the git subcommand after global options', () => {
    expect([['--no-pager', '-C', 'repo', 'status'], ['--version'], []].map(gitSubcommand)).toEqual([
      'status',
      undefined,
      undefined,
    ]);
  });
});

describe('wrapper calls', () => {
  it('reads the command a wrapper takes from its parameters', () => {
    expect(
      wrapped(
        [
          "function spread(command = 'sh', ...rest) { spawnSync(command, rest); }",
          "function fixed(...args) { execFileSync('git', args); }",
          "spread('git', 'init');",
          "fixed('clone');",
        ].join('\n'),
      ),
    ).toEqual([
      ['git', 'init'],
      ['git', 'clone'],
    ]);
  });

  it('reads nothing from a wrapper that passes none of its parameters on', () => {
    expect(
      wrapped(
        [
          "function status(name) { report(name); execFileSync('git'); }",
          "function destructured({ cwd }) { execSync('git init', { cwd }); }",
          "status('a');",
          "destructured({ cwd: '.' });",
          'new status();',
          'unknown();',
        ].join('\n'),
      ),
    ).toEqual([undefined, undefined, undefined, undefined]);
  });
});

const perTest = typescriptRuleTester();
const HELPER = `import { execFileSync } from 'node:child_process';
function setup() { new Map(); execFileSync('git', ['init']); }`;

perTest.run('no-git-repository-per-test with a shared helper', noRepositoryPerTest, {
  valid: [],
  invalid: [
    {
      filename: '/repo/src/a.test.ts',
      code: `${HELPER}\nit('a', () => setup()); it('b', () => setup());`,
      errors: [{ messageId: 'repositoryPerTest' }],
    },
  ],
});
