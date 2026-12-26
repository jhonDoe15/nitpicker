import { setupFilesIn } from '../../../../eslint-config/test-honesty/setup-files.mts';
import { isTestSetupFile } from './setup-files.mts';
import { projectRelative, runnerOf } from '../../runner-apis/runner-option.mts';
import { readLayout } from '../../../../head-policy.mts';

export function allowsTestWrites(filename: string, cwd: string): boolean {
  const relative = projectRelative(filename, cwd);
  if (readLayout().isTestFile(relative) || isTestSetupFile(filename)) {
    return true;
  }
  const runner = runnerOf({ options: [] });
  return new Set(setupFilesIn(cwd, runner)).has(relative);
}
