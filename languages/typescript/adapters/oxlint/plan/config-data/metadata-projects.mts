import path from 'node:path';
import type { Linter } from 'eslint';
import { parsedTsconfig } from '../../../../preset/modules/tsconfig-files.mts';
import { fieldOf, isText } from '../../../../../../shared/values/readers.mts';

type ParserProjects = {
  readonly projects?: readonly string[];
  readonly tsconfigRoot?: string;
};

const METADATA_RULE = '@typescript-eslint/consistent-type-imports';

/** The tsconfig files the parser is told to use, by the names the entry gives, and the folder they start from. */
export function parserProjectsOf(entry: Linter.Config): ParserProjects {
  const parserOptions = fieldOf(entry.languageOptions, 'parserOptions');
  const project = fieldOf(parserOptions, 'project');
  const tsconfigRoot = fieldOf(parserOptions, 'tsconfigRootDir');
  const named: readonly unknown[] = project === true ? ['tsconfig.json'] : [project].flat();
  return {
    ...(project === undefined ? {} : { projects: named.filter(isText) }),
    ...(isText(tsconfigRoot) ? { tsconfigRoot } : {}),
  };
}

function emitsMetadata(configFile: string): boolean {
  const { options } = parsedTsconfig(configFile);
  return options['experimentalDecorators'] === true && options['emitDecoratorMetadata'] === true;
}

/**
 * The tsconfig files that make TypeScript write decorator metadata, each as its folder and name. A file with
 * decorators needs its type imports as values there, so the rule that wants `import type` is off for it.
 */
export function metadataProjectsOf(
  entries: readonly Linter.Config[],
): (readonly [root: string, name: string])[] {
  if (!entries.some(({ rules }) => rules !== undefined && METADATA_RULE in rules)) {
    return [];
  }
  const parsers = entries.map(parserProjectsOf);
  const roots = new Set(parsers.flatMap(({ tsconfigRoot }) => tsconfigRoot ?? []));
  const names = new Set(parsers.flatMap(({ projects = [] }) => projects));
  return [...roots]
    .flatMap((root) => [...names].map((name) => [root, name] as const))
    .filter(([root, name]) => emitsMetadata(path.resolve(root, name)));
}
