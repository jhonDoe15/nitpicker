import { escapeRegExp } from '../../../../shared/paths/glob.mts';
import { fieldOf, fieldsOf, parseJson } from '../../../../shared/values/readers.mts';
import { normalizeRequirementName } from '../dependencies/requirement-names.mts';
import { readProjectFile } from '../project-files.mts';

const PACKAGE_LOCKS = ['uv.lock', 'poetry.lock', 'pdm.lock', 'pylock.toml'];
const REQUIREMENTS = 'requirements.txt';
const PIPFILE_LOCK = 'Pipfile.lock';

function captured(text: string, pattern: RegExp): string[] {
  return [...text.matchAll(pattern)].map(([, version]) => String(version));
}

function packageEntry(library: string): RegExp {
  return new RegExp(
    `^name = "${escapeRegExp(library)}"\\r?\\n(?:[a-z-]+ = .*\\r?\\n)*?version = "([^"]+)"`,
    'gmu',
  );
}

function exactPin(library: string): RegExp {
  return new RegExp(`^${escapeRegExp(library)}(?:\\[[^\\]]*\\])?\\s*==\\s*([^\\s;,\\\\]+)`, 'gimu');
}

function parsedLock(text: string): { readonly value?: unknown; readonly error?: unknown } {
  try {
    return { value: parseJson(text) };
  } catch (error) {
    return { error };
  }
}

function pipfileVersions(text: string, library: string): string[] {
  return Object.values(fieldsOf(parsedLock(text).value))
    .flatMap((category) => Object.entries(fieldsOf(category)))
    .filter(([name]) => normalizeRequirementName(name) === library)
    .map(([, locked]) => fieldOf(locked, 'version'))
    .filter((version) => typeof version === 'string');
}

export function lockedVersions(projectRoot: string, library: string): string[] {
  const locks = PACKAGE_LOCKS.flatMap((file) =>
    captured(readProjectFile(projectRoot, file) ?? '', packageEntry(library)),
  );
  return [
    ...locks,
    ...captured(readProjectFile(projectRoot, REQUIREMENTS) ?? '', exactPin(library)),
    ...pipfileVersions(readProjectFile(projectRoot, PIPFILE_LOCK) ?? '', library),
  ];
}
