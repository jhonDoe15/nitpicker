import path from 'node:path';
import {
  configError,
  DRIVE_LETTER,
  FEATURE_LAYOUT_KEYS,
  GLOB_CHARACTER,
  PARENT_SEGMENT,
  validateFolderGlobs,
  validateStringArray,
} from '../../../shared/config.mts';
import { factRuleSettings } from '../../../shared/project-rules/fact-rules.mts';
import { fieldOf, textsOf, isPlainObject } from '../../../shared/values/readers.mts';
import { didYouMean } from '../../../shared/messages/closest-match.mts';

export const TYPESCRIPT_PRESETS: readonly (string | undefined)[] = [
  undefined,
  'typescript',
  'javascript',
];

export const LAYOUT_KEYS = [
  'sourceRoots',
  'testRoots',
  'excludedGlobs',
  'entryPoints',
  ...FEATURE_LAYOUT_KEYS,
];

const GLOB_LAYOUT_KEYS = ['excludedGlobs', 'entryPoints'];

export function layoutKeysFor(preset: string | undefined, history?: unknown): string[] {
  const settings = [
    ...factRuleSettings(preset ?? 'typescript'),
    ...(fieldOf(history, 'coChange') === true ? ['layout.featureRoots'] : []),
  ];
  if (TYPESCRIPT_PRESETS.includes(preset)) {
    return LAYOUT_KEYS;
  }
  const supported = new Set(settings);
  return FEATURE_LAYOUT_KEYS.filter((key) => supported.has(`layout.${key}`));
}

export function validateLayout(
  layout: unknown,
  preset: string | undefined,
  history: unknown,
): void {
  if (!isPlainObject(layout)) {
    throw configError('"layout" must be an object');
  }
  const allowed = layoutKeysFor(preset, history);
  for (const [key, value] of Object.entries(layout)) {
    if (LAYOUT_KEYS.includes(key) && !allowed.includes(key)) {
      throw configError(
        `"layout.${key}" is not supported with "preset": "${String(preset)}": it describes TypeScript source folders. Layout keys with ${String(preset)}: ${allowed.join(', ')}`,
      );
    }
    validateLayoutEntry(key, value, { allowed, wholeProject: coversProject(layout) });
  }
}

function coversProject(layout: Record<string, unknown>): boolean {
  return textsOf(layout['sourceRoots']).some((root) => isProjectRootSpelling(root));
}

function validateLayoutEntry(
  key: string,
  value: unknown,
  {
    allowed,
    wholeProject,
  }: { readonly allowed: readonly string[]; readonly wholeProject: boolean },
): void {
  if (!allowed.includes(key)) {
    const suggestion = didYouMean(key, allowed);
    throw configError(
      `unknown layout key "${key}"${suggestion === '' ? `. Allowed layout keys: ${allowed.join(', ')}` : suggestion}`,
    );
  }
  validateStringArray(value, `layout.${key}`);
  if (FEATURE_LAYOUT_KEYS.includes(key)) {
    validateFolderGlobs(key, value);
    return;
  }
  if (GLOB_LAYOUT_KEYS.includes(key)) {
    return;
  }
  validateRoots(key, textsOf(value), key === 'sourceRoots' || wholeProject);
}

function validateRoots(key: string, roots: readonly string[], mayBeProject: boolean): void {
  if (roots.length === 0) {
    throw configError(`"layout.${key}" must not be empty`);
  }
  for (const root of roots) {
    if (!isProjectRelativeDirectory(root, mayBeProject)) {
      throw configError(`"layout.${key}" entries must be directories inside the project: ${root}`);
    }
  }
}

function isProjectRootSpelling(root: string): boolean {
  return root
    .replaceAll('\\', '/')
    .split('/')
    .every((segment) => segment === '' || segment === '.');
}

function isProjectRelativeDirectory(root: string, mayBeProject: boolean): boolean {
  const normalized = root.replaceAll('\\', '/');
  if (!mayBeProject && isProjectRootSpelling(normalized)) {
    return false;
  }
  return (
    !path.isAbsolute(normalized) &&
    !DRIVE_LETTER.test(normalized) &&
    !GLOB_CHARACTER.test(normalized) &&
    normalized.length > 0 &&
    !PARENT_SEGMENT.test(normalized)
  );
}
