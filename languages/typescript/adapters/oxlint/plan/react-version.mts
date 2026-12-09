import { createRequire } from 'node:module';
import path from 'node:path';
import { fieldOf } from '../../../../../shared/values/readers.mts';
import type { PlanGroup } from './oxlint-shapes.mts';

const FALLBACK_VERSION = '19.3.0';
const PRERELEASE = String.raw`(?:-([\da-z-]+(?:\.[\da-z-]+)*))?`;
const BUILD = String.raw`(?:\+[\da-z-]+(?:\.[\da-z-]+)*)?`;
const SEMVER = new RegExp(
  String.raw`^[v^~<>=]*(\d+)(?:\.([x*]|\d+)(?:\.([x*]|\d+)(?:\.([x*]|\d+))?${PRERELEASE}${BUILD})?)?$`,
  'iu',
);
const REACT_18 = [18, 0, 0, 0];
const WILDCARDS = new Set(['*', 'x', 'X']);
const STRINGS_RENDER = 'react-x/no-leaked-conditional-rendering.strings-allowed';

function installedVersion(projectRoot: string): { readonly version: string } {
  try {
    const version = fieldOf(createRequire(`${projectRoot}${path.sep}`)('react'), 'version');
    return { version: typeof version === 'string' ? version : FALLBACK_VERSION };
  } catch {
    return { version: FALLBACK_VERSION };
  }
}

function reactVersion(group: PlanGroup, projectRoot: string): string {
  const version = fieldOf(fieldOf(group.settings, 'react-x'), 'version');
  return typeof version === 'string' && version !== '' && version !== 'detect'
    ? version
    : installedVersion(projectRoot).version;
}

function isBefore18(version: string): boolean {
  const found = SEMVER.exec(version);
  if (found === null) {
    return false;
  }
  const segments = found.slice(1, 1 + REACT_18.length);
  for (const [index, target] of REACT_18.entries()) {
    const segment = segments[index] ?? '0';
    if (!WILDCARDS.has(segment) && Number.parseInt(segment, 10) !== target) {
      return Number.parseInt(segment, 10) < target;
    }
  }
  return found[5] !== undefined;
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
