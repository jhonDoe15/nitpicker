import { readFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { writeFiles } from '../../../../../../core/diff/git/test-support/fixture-files.mts';
import { useGitFixtures } from '../../../../../../core/diff/git/test-support/git-repository.mts';
import { PACKAGE_ROOT } from '../../../../../../core/tooling/tool-resolution.mts';
import { fieldOf, parseJson } from '../../../../../../shared/values/readers.mts';
import { testOptions } from '../../../test-runners/test-support/test-options.mts';
import { openMutationChecker } from '../../../mutation-checker/survivors/check-survivors.mts';
import { createdFilesTracker, writeStrykerTsconfig } from './stryker-config.mts';

const { temporaryRoot } = useGitFixtures();

describe('the mutation type-check config of a project on TypeScript below 5.7', () => {
  it('accepts the options and keeps the defaults of that TypeScript', async () => {
    const projectRoot = path.join(temporaryRoot('nitpicker-diff-'), 'head');
    writeFiles(projectRoot, {
      'package.json': '{"name":"p","type":"module"}\n',
      'tsconfig.json': '{"compilerOptions":{"types":[]},"include":["src"]}\n',
      'src/first.ts': 'export const first = 1;\n',
      'node_modules/typescript/package.json': '{"version":"5.6.3","main":"lib/typescript.js"}\n',
      'node_modules/typescript/lib/typescript.js': '',
    });
    const options = testOptions({
      projectRoot,
      policyRoot: PACKAGE_ROOT,
      liveProjectRoot: PACKAGE_ROOT,
    });
    const tsconfig = writeStrykerTsconfig(options, {
      sourceRelativePath: 'tsconfig.stryker.json',
      createdFiles: createdFilesTracker(),
    });
    const prepared = await openMutationChecker({ options, tsconfig, engine: 'project' });
    await prepared.checker.close();
    const written = parseJson(readFileSync(prepared.tsconfigPath, 'utf8'));

    expect(fieldOf(fieldOf(written, 'compilerOptions'), 'ignoreDeprecations')).toEqual('6.0');
  });
});
