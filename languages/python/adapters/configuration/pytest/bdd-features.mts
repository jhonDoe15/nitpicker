import { existsSync, readdirSync, statSync } from 'node:fs';
import path from 'node:path';
import { appendAll } from '../../../../../shared/lists/lists.mts';
import { inMatchingFolder } from '../../../../../shared/project-files/folders/matching-folders.mts';

const FEATURE_FILE = '.feature';
const STEP_FOLDERS = ['steps', 'step_defs'];
const ENVIRONMENT = 'environment.py';
const HIDDEN_PREFIX = '.';

export function isDirectory(absolute: string): boolean {
  return existsSync(absolute) && statSync(absolute).isDirectory();
}

function hasStepCode(absolute: string): boolean {
  return (
    existsSync(path.join(absolute, ENVIRONMENT)) ||
    STEP_FOLDERS.some((name) => isDirectory(path.join(absolute, name)))
  );
}

function holdsFeatureFiles(absolute: string): boolean {
  const pending = [absolute];
  for (const directory of pending) {
    const entries = readdirSync(directory, { withFileTypes: true });
    if (entries.some((entry) => entry.isFile() && entry.name.endsWith(FEATURE_FILE))) {
      return true;
    }
    appendAll(
      pending,
      entries
        .filter((entry) => entry.isDirectory() && !entry.name.startsWith(HIDDEN_PREFIX))
        .map((entry) => path.join(directory, entry.name)),
    );
  }
  return false;
}

export function bddFeatureMatcher(projectRoot: string): (file: string) => boolean {
  return inMatchingFolder((folder) => {
    const absolute = path.join(projectRoot, folder);
    return hasStepCode(absolute) && holdsFeatureFiles(absolute);
  });
}
