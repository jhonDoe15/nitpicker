import type { Linter } from 'eslint';
import { createRequire } from 'node:module';
import path from 'node:path';
import type TypeScript from 'typescript';
import { projectFilePaths } from '../../../../../shared/project-files/project-files.mts';
import { selectTypeScriptApi } from '../../../typescript-api/api-selection.mts';
import {
  checksJavascript,
  projectTsconfigs,
  readJsonc,
  referencedTsconfigs,
} from '../../modules/tsconfig-files.mts';

export type JavascriptLayout = {
  readonly javascript: boolean;
  readonly typescriptProject?: string | undefined;
  readonly isExcluded: (file: string) => boolean;
  readonly projectCodeFiles?: (projectRoot: string) => readonly string[];
};

type ConfigCoverage = {
  readonly directory: string;
  readonly checked: boolean;
  readonly files: ReadonlySet<string>;
};

function isTypeScriptApi(value: unknown): value is typeof TypeScript {
  return typeof value === 'object' && value !== null && 'parseJsonConfigFileContent' in value;
}

export function loadTypeScript(apiFile: string = selectTypeScriptApi().file): typeof TypeScript {
  const loaded: unknown = createRequire(import.meta.url)(apiFile);
  if (!isTypeScriptApi(loaded)) {
    throw new TypeError('The selected TypeScript API does not load.');
  }
  return loaded;
}

export const UNSAFE_ANY_RULES = [
  '@typescript-eslint/no-unsafe-member-access',
  '@typescript-eslint/no-unsafe-assignment',
  '@typescript-eslint/no-unsafe-call',
  '@typescript-eslint/no-unsafe-argument',
  '@typescript-eslint/no-unsafe-return',
  '@typescript-eslint/restrict-template-expressions',
  '@typescript-eslint/restrict-plus-operands',
];

export const UNTYPED_JAVASCRIPT_RULES = [
  ...UNSAFE_ANY_RULES,
  '@typescript-eslint/no-unnecessary-condition',
];

const JAVASCRIPT_FILES = ['**/*.{js,mjs,cjs,jsx}'];
const JAVASCRIPT_FILE = /\.(?:jsx?|[cm]js)$/u;
const SKIPPED_DIRECTORIES = new Set(['node_modules', '.git']);
const GLOB_CHARACTER = /[!*?{}[\]()+@\\]/gu;

function selectedConfigs(file: string): string[] {
  const found = new Set([file]);
  for (const current of found) {
    for (const reference of referencedTsconfigs(current)) {
      found.add(reference);
    }
  }
  return [...found];
}

function configFiles(
  projectRoot: string,
  tsconfigFile: string,
  layout: JavascriptLayout,
): string[] {
  if (layout.typescriptProject !== undefined) {
    return selectedConfigs(tsconfigFile);
  }
  const files = projectFilePaths(projectRoot, {
    skipDirectory: (_absolute, entry) => SKIPPED_DIRECTORIES.has(entry.name),
  });
  const configs = projectTsconfigs(projectRoot, files, layout.isExcluded);
  return [...new Set([tsconfigFile, ...configs.map((file) => path.resolve(projectRoot, file))])];
}

function configCoverage(file: string, typescript: typeof TypeScript): ConfigCoverage {
  const directory = path.dirname(file);
  const parsed = typescript.parseJsonConfigFileContent(
    readJsonc(file),
    typescript.sys,
    directory,
    { allowJs: true },
    file,
  );
  const checked = parsed.options.checkJs === true;
  const files = checked
    ? typescript
        .createProgram({ rootNames: parsed.fileNames, options: parsed.options })
        .getSourceFiles()
        .map((source) => source.fileName)
    : parsed.fileNames;
  return { directory, checked, files: new Set(files.map((name) => path.resolve(name))) };
}

function checkedFiles(
  { projectRoot, tsconfigFile, layout }: JavascriptOptions,
  projectCodeFiles: (projectRoot: string) => readonly string[],
): string[] {
  const files = projectCodeFiles(projectRoot).filter((file) => JAVASCRIPT_FILE.test(file));
  if (files.length === 0) {
    return [];
  }
  const typescript = loadTypeScript();
  const configs = configFiles(projectRoot, tsconfigFile, layout)
    .map((file) => configCoverage(file, typescript))
    .toSorted((left, right) => right.directory.length - left.directory.length);
  return files.filter(
    (file) => configs.find((config) => config.files.has(path.resolve(projectRoot, file)))?.checked,
  );
}

type JavascriptOptions = {
  readonly tsconfigFile: string;
  readonly layout: JavascriptLayout;
  readonly projectRoot: string;
};

/** The JavaScript files a TypeScript project checks, as globs; undefined where nothing says JavaScript is unchecked. */
export function checkedJavascript({
  tsconfigFile,
  layout,
  projectRoot = path.dirname(tsconfigFile),
}: Omit<JavascriptOptions, 'projectRoot'> & { readonly projectRoot?: string }):
  | string[]
  | undefined {
  if (layout.javascript) {
    return undefined;
  }
  if (typeof layout.projectCodeFiles === 'function') {
    return checkedFiles({ projectRoot, tsconfigFile, layout }, layout.projectCodeFiles).map(
      (file) => file.replace(GLOB_CHARACTER, '\\$&'),
    );
  }
  return checksJavascript(tsconfigFile) ? undefined : [];
}

export function untypedJavascriptConfig(
  options: Omit<JavascriptOptions, 'projectRoot'> & { readonly projectRoot?: string },
): Linter.Config[] {
  const ignores = checkedJavascript(options);
  if (ignores === undefined) {
    return [];
  }
  return [
    {
      files: JAVASCRIPT_FILES,
      ...(ignores.length === 0 ? {} : { ignores }),
      rules: Object.fromEntries(UNTYPED_JAVASCRIPT_RULES.map((rule) => [rule, 'off'])),
    },
  ];
}
