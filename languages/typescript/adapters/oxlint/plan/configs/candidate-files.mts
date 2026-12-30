import { globSync } from 'node:fs';

const ANY_NAME = /^(?<start>.*\*)\.\{(?<extensions>\w+(?:,\w+)+)\}$/u;
const NAMED = /^(?<start>.*\*\*\/\*)\..+(?<end>\.\{\w+(?:,\w+)+\})$/u;

export function normalizedFiles(files: readonly string[]): string[] {
  return [...new Set(files.map((file) => file.replaceAll('\\', '/')))].sort();
}

function filesMatching(root: string, globs: readonly string[]): string[] {
  return globSync([...globs], {
    cwd: root,
    exclude: (entry) => entry === 'node_modules' || entry.endsWith('/node_modules'),
  });
}

/**
 * The files the globs name, without a walk per extension: Node expands `*.{ts,tsx}` into one pattern per extension,
 * so such globs are asked as `*` and their extension is compared here. A glob for `*.test.{ts,tsx}` beside the one
 * for `*.{ts,tsx}` of the same folder adds nothing.
 */
export function candidateFiles(root: string, globs: readonly string[]): string[] {
  const asked = new Set(globs);
  const needed = [...asked].filter((glob) => {
    const { start, end } = NAMED.exec(glob)?.groups ?? {};
    return start === undefined || !asked.has(`${start}${String(end)}`);
  });
  const byExtensions = Map.groupBy(needed, (glob) => ANY_NAME.exec(glob)?.groups?.['extensions']);
  return normalizedFiles(
    [...byExtensions].flatMap(([extensions, group]) => {
      if (extensions === undefined) {
        return filesMatching(root, group);
      }
      const endings = extensions.split(',').map((extension) => `.${extension}`);
      const starts = group.map((glob) => glob.replace(ANY_NAME, '$<start>'));
      return filesMatching(root, starts).filter((file) =>
        endings.some((end) => file.endsWith(end)),
      );
    }),
  );
}
