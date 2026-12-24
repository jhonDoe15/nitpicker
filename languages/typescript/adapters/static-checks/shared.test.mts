import path from 'node:path';
import { afterAll, describe, expect, it } from 'vitest';
import { PACKAGE_ROOT } from '../../../../core/tooling/tool-resolution.mts';
import { writeFileTree } from '../test-support/file-tree.mts';
import { realDirectoryMaker } from '../test-support/temporary-roots.mts';
import { runNodeTool } from './shared.mts';
import { policyPath } from './policy/policy-path.mts';

const temporaryDirectory = realDirectoryMaker(afterAll);

function run(projectRoot: string, acceptedStatus = 99) {
  return runNodeTool({
    options: {
      analyzerName: 'prettier-format',
      kind: 'prettier',
      projectRoot,
      policyRoot: PACKAGE_ROOT,
      toolRoot: PACKAGE_ROOT,
      liveProjectRoot: PACKAGE_ROOT,
      configRelativePath: '.prettierrc.json',
      ignoreRelativePath: undefined,
      includeOnly: undefined,
      exclude: undefined,
      patterns: [],
    },
    relativeToolPath: 'prettier/bin/prettier.cjs',
    toolArguments: ['--version'],
    acceptedStatuses: [acceptedStatus],
  });
}

describe('a tool of a static check', () => {
  it('passes on the failure to start', () => {
    const missing = path.join(temporaryDirectory('nitpicker-static-tool-'), 'missing');

    expect(() => run(missing)).toThrow(/ENOENT/u);
  });

  it('returns the result of a status it accepts', () => {
    expect(run(PACKAGE_ROOT, 0).status).toBe(0);
  });

  it('refuses a status it does not accept', () => {
    expect(() => run(PACKAGE_ROOT)).toThrow(/^prettier exited with 0: \d/u);
  });
});

describe('a policy path', () => {
  it('must name a regular file', () => {
    const root = temporaryDirectory('nitpicker-policy-path-');
    writeFileTree(root, { 'folder/file': '' });

    expect(() => policyPath(root, 'folder')).toThrow(
      new Error('Policy path is not a regular file: folder'),
    );
  });
});
