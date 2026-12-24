import { escapeRegExp } from '../../../../shared/paths/glob.mts';
import { fieldOf, fieldsOf, parseJson } from '../../../../shared/values/readers.mts';
import { normalizeRequirementName } from '../dependencies/requirement-names.mts';
import { readProjectFile } from '../project-files.mts';

const PACKAGE_LOCKS = ['uv.lock', 'poetry.lock', 'pdm.lock', 'pylock.toml'];
const REQUIREMENTS = 'requirements.txt';
const PIPFILE_LOCK = 'Pipfile.lock';

function packageVersions(text: string, library: string): string[] {
  const entry = new RegExp(
    `^name = "${escapeRegExp(library)}"\\r?\\n(?:[a-z-]+ = .*\\r?\\n)*?version = "([^"]+)"`,
    'gmu',
  );
  return [...text.matchAll(entry)].map(([, version]) => String(version));
}

function pinnedVersions(text: string, library: string): string[] {
  const pin = new RegExp(
    `^${escapeRegExp(library)}(?:\\[[^\\]]*\\])?\\s*==\\s*([^\\s;,\\\\]+)`,
    'gimu',
  );
  return [...text.matchAll(pin)].map(([, version]) => String(version));
}

function pipfileVersions(text: string, library: string): string[] {
  if (!text.includes(`"${library}"`)) {
    return [];
  }
  return Object.values(fieldsOf(parsedLock(text)))
    .flatMap((category) => Object.entries(fieldsOf(category)))
    .filter(([name]) => normalizeRequirementName(name) === library)
    .map(([, locked]) => fieldOf(locked, 'version'))
    .filter((version) => typeof version === 'string');
}

function parsedLock(text: string): unknown {
  try {
    return parseJson(text);
  } catch {
    return {};
  }
}

export function lockedVersions(projectRoot: string, library: string): string[] {
  const locks = PACKAGE_LOCKS.flatMap((file) =>
    packageVersions(readProjectFile(projectRoot, file) ?? '', library),
  );
  return [
    ...locks,
    ...pinnedVersions(readProjectFile(projectRoot, REQUIREMENTS) ?? '', library),
    ...pipfileVersions(readProjectFile(projectRoot, PIPFILE_LOCK) ?? '', library),
  ];
}
