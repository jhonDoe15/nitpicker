import { createRequire } from 'node:module';
import path from 'node:path';
import { fieldOf } from '../../../../../shared/values/readers.mts';
import type { PlanGroup } from './oxlint-shapes.mts';

const FALLBACK_VERSION = '19.3.0';
const VERSION = /^v?(\d+)(?:\.(\d+))?(?:\.(\d+))?(-.+)?$/u;
const STRINGS_RENDER = 'react-x/no-leaked-conditional-rendering.strings-allowed';

function detectedVersion(projectRoot: string): string {
  try {
    const version = fieldOf(createRequire(`${projectRoot}${path.sep}`)('react'), 'version');
    return typeof version === 'string' ? version : FALLBACK_VERSION;
  } catch {
    return FALLBACK_VERSION;
  }
}

export function reactVersion(group: PlanGroup, projectRoot: string): string {
  const version = fieldOf(fieldOf(group.settings, 'react-x'), 'version');
  return typeof version === 'string' && version !== '' && version !== 'detect'
    ? version
    : detectedVersion(projectRoot);
}

function isBefore18(version: string): boolean {
  const found = VERSION.exec(version);
  if (found === null) {
    return false;
  }
  const [, major = '0', minor = '0', patch = '0', prerelease] = found;
  if (Number(major) !== 18) {
    return Number(major) < 18;
  }
  return Number(minor) === 0 && Number(patch) === 0 && prerelease !== undefined;
}

export function reactSettings(
  group: PlanGroup,
  projectRoot: string,
  chosen: ReadonlySet<string>,
): string[] {
  if (!Object.keys(group.rules).some((id) => id.startsWith('react-x/') && chosen.has(id))) {
    return [];
  }
  return [`${STRINGS_RENDER}=${String(!isBefore18(reactVersion(group, projectRoot)))}`];
}
