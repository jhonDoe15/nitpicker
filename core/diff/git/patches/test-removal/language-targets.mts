import path from 'node:path';

const IMPORT_FOLLOWED_TEST = /\.[cm]?[jt]sx?$/u;

const LANGUAGE_FAMILIES: readonly (readonly string[])[] = [
  ['.rs'],
  ['.java', '.kt', '.kts', '.groovy', '.scala'],
  ['.py'],
  ['.go'],
];

export function followsImports(file: string): boolean {
  return IMPORT_FOLLOWED_TEST.test(file);
}

function familyOf(file: string): readonly string[] | undefined {
  const extension = path.posix.extname(file);
  return LANGUAGE_FAMILIES.find((family) => family.includes(extension));
}

function insideProject(file: string, project: string): boolean {
  return project === '' || file.startsWith(`${project}/`);
}

export function sameLanguageTargetsOf(
  testFiles: readonly string[],
  { project, files }: { readonly project: string; readonly files: ReadonlySet<string> },
): Set<string> | undefined {
  const extensions = new Set<string>();
  for (const file of testFiles) {
    const family = familyOf(file);
    if (family === undefined) {
      return undefined;
    }
    for (const extension of family) {
      extensions.add(extension);
    }
  }
  const prefixLength = project === '' ? 0 : project.length + 1;
  const targets = new Set<string>();
  for (const file of files) {
    if (extensions.has(path.posix.extname(file)) && insideProject(file, project)) {
      targets.add(file.slice(prefixLength));
    }
  }
  return targets;
}
