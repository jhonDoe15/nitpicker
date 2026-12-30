import { memoized } from '../../../../../../../shared/values/caching/memoized.mts';
import { setupFilesIn } from '../../../../eslint-config/test-honesty/setup-files.mts';
import { isTestSetupFile } from './setup-files.mts';
import { projectRelative, runnerOf } from '../../runner-apis/runner-option.mts';
import { perLayout } from '../../../../head-policy.mts';

const testWriters = perLayout((layout) => {
  const setupFiles = memoized(
    (cwd: string) => new Set(setupFilesIn(cwd, runnerOf({ options: [] }))),
  );
  return (filename: string, cwd: string): boolean => {
    const relative = projectRelative(filename, cwd);
    return (
      layout.isTestFile(relative) || isTestSetupFile(filename) || setupFiles(cwd).has(relative)
    );
  };
});

export function allowsTestWrites(filename: string, cwd: string): boolean {
  return testWriters()(filename, cwd);
}
