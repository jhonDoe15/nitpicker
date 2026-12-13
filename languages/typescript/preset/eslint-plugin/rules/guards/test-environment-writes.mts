import { setupFilesIn } from '../../../eslint-config/test-honesty/setup-files.mts';
import { isTestSetupFile } from '../modules/entry/setup-files.mts';
import { projectRelative, runnerOf } from '../runner-apis/runner-option.mts';
import { readLayout } from '../typed/policy-views.mts';

const setups = new Map<string, ReadonlySet<string>>();

export function allowsTestWrites(filename: string, cwd: string): boolean {
  const relative = projectRelative(filename, cwd);
  if (readLayout().isTestFile(relative) || isTestSetupFile(filename)) {
    return true;
  }
  const runner = runnerOf({ options: [] });
  const key = JSON.stringify([cwd, runner]);
  let files = setups.get(key);
  if (files === undefined) {
    files = new Set(setupFilesIn(cwd, runner));
    setups.set(key, files);
  }
  return files.has(relative);
}
