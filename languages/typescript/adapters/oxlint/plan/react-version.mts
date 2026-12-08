import { createRequire } from 'node:module';
import path from 'node:path';
import { fieldOf } from '../../../../../shared/values/readers.mts';
import type { PlanGroup } from './oxlint-shapes.mts';

const FALLBACK_VERSION = '19.3.0';
const SEMVER =
  /^[v^~<>=]*?(\d+)(?:\.([x*]|\d+)(?:\.([x*]|\d+)(?:\.([x*]|\d+))?(?:-([\da-z-]+(?:\.[\da-z-]+)*))?(?:\+[\da-z-]+(?:\.[\da-z-]+)*)?)?)?$/iu;
const WILDCARDS = new Set(['*', 'x', 'X']);
const STRINGS_RENDER = 'react-x/no-leaked-conditional-rendering.strings-allowed';

const detected = new Map<string, string>();

function detectedVersion(projectRoot: string): string {
  const known = detected.get(projectRoot);
  if (known !== undefined) {
    return known;
  }
  const version = requiredVersion(projectRoot);
  detected.set(projectRoot, version);
  return version;
}

function requiredVersion(projectRoot: string): string {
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
  const found = SEMVER.exec(version);
  if (found === null) {
    return false;
  }
  const segments = found.slice(1, 5);
  for (const [index, target] of [18, 0, 0, 0].entries()) {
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
