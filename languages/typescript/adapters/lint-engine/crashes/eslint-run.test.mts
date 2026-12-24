import path from 'node:path';
import { afterAll, describe, expect, it } from 'vitest';
import { writeFileTree } from '../../test-support/file-tree.mts';
import { realDirectoryMaker } from '../../test-support/temporary-roots.mts';
import { runLintEngine } from '../lint-engine.mts';

const temporaryDirectory = realDirectoryMaker(afterAll);
const MANIFEST = JSON.stringify({
  name: 'old-plugin',
  version: '1.0.0',
  peerDependencies: { eslint: '^1.0.0' },
});

function lint(script: string, timeoutMs = 30_000) {
  const projectRoot = temporaryDirectory('nitpicker-eslint-run-');
  writeFileTree(projectRoot, { 'eslint.mjs': script, 'node_modules/old/package.json': MANIFEST });
  return runLintEngine({
    options: {
      projectRoot,
      liveProjectRoot: projectRoot,
      environment: {},
      eslintCliPath: path.join(projectRoot, 'eslint.mjs'),
      patterns: ['.'],
      timeoutMs,
      configRelativePath: 'eslint.config.mjs',
    },
    policyConfigPath: path.join(projectRoot, 'policy.mjs'),
  });
}

describe('the end of an ESLint process', () => {
  it('gives the parsed results of a run', async () => {
    await expect(lint("process.stdout.write('[]');")).resolves.toEqual({
      results: [],
      crashes: [],
    });
  });

  it.each([
    ['without diagnostics', '', /^ESLint did not produce valid JSON$/u],
    [
      'with diagnostics',
      "process.stderr.write('oops');",
      /^ESLint did not produce valid JSON: oops$/u,
    ],
  ])('refuses output that is not JSON %s', async (_name, script, message) => {
    await expect(lint(script)).rejects.toThrow(message);
  });

  it('says that the run timed out', async () => {
    await expect(lint('setInterval(() => {}, 1000);', 300)).rejects.toThrow(
      /^ESLint timed out after 300 ms\. See \S+$/u,
    );
  });

  it('passes on the failure of a run that printed more than nitpicker keeps', async () => {
    const script = "process.stdout.write('x'.repeat(53 * 1024 * 1024));";

    await expect(lint(script)).rejects.toThrow(/^spawn \S+ ENOBUFS$/u);
  });

  it('names a package that cannot run with this ESLint', async () => {
    const script =
      "process.stderr.write('TypeError: gone\\n at f (node_modules/old/index.js:1:1)'); process.exit(2);";

    await expect(lint(script)).rejects.toThrow(/^old-plugin 1\.0\.0 cannot run with ESLint \d+ /u);
  });

  it('gives the status of a run that said nothing', async () => {
    await expect(lint('process.exit(3);')).rejects.toThrow(
      /^ESLint exited with 3: no diagnostic output$/u,
    );
  });
});
