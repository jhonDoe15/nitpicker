import { existsSync, readFileSync } from 'node:fs';
import path from 'node:path';
import type TypeScript from 'typescript';
import { lazyTypeScriptApi } from '../../typescript-api/lazy-typescript-api.mts';
import { parsedByOlderApi } from '../../typescript-api/older-config/older-config.mts';
import { writtenLibs } from '../../adapters/typecheck/removed-options/inherited-config.mts';
import { attempt } from '../../../../shared/values/attempt/attempt.mts';
import { fieldOf, listOf, textOf, textsOf } from '../../../../shared/values/readers.mts';
import { DEPENDENCY_FOLDER_PATH } from '../../../../shared/patterns/file-patterns.mts';
import { isRunFile } from '../../../../shared/project-files/folders/entry-digests.mts';
import { posixRelative } from '../../../../shared/project-files/tree-walk.mts';

export const PROJECT_TSCONFIG = 'tsconfig.json';

function typescriptCompiler(): typeof TypeScript {
  return lazyTypeScriptApi();
}

export function typescriptVersion(): string {
  return typescriptCompiler().version;
}

/** Plain JSON is read without the compiler, which takes long to load. */
export function readJsonc(file: string): unknown {
  const plain = attempt((): unknown => JSON.parse(readFileSync(file, 'utf8')));
  if (plain.ok) {
    return plain.value;
  }
  const typescript = typescriptCompiler();
  const result = typescript.readConfigFile(file, (name) => typescript.sys.readFile(name));
  const config: unknown = result.config;
  return config;
}

export function parsedTsconfig(configFile: string): TypeScript.ParsedCommandLine {
  const typescript = typescriptCompiler();
  return parsedByOlderApi(typescript, readJsonc(configFile), {
    directory: path.dirname(configFile),
    configPath: configFile,
    readDirectory: () => [],
  });
}

export function projectRootFiles(projectDirectory: string, configName: string): string[] {
  const configFile = path.join(projectDirectory, configName);
  return configFileNames(configFile)
    .map((file) => `./${path.relative(projectDirectory, file).split(path.sep).join('/')}`)
    .filter((file) => !file.startsWith('./..'));
}

function ownFiles(directory: string, files: readonly string[]): string[] {
  return files
    .map((file) => path.resolve(file))
    .filter((file) => !isRunFile(posixRelative(directory, file)));
}

export function configFileNames(configFile: string): string[] {
  const directory = path.dirname(configFile);
  const { fileNames } = parsedByOlderApi(typescriptCompiler(), readJsonc(configFile), {
    directory,
    configPath: configFile,
  });
  return ownFiles(directory, fileNames);
}

export function includedFileNames(
  directory: string,
  {
    include,
    exclude,
  }: { readonly include: readonly string[]; readonly exclude: readonly string[] },
): string[] {
  const typescript = typescriptCompiler();
  const { fileNames } = typescript.parseJsonConfigFileContent(
    { include, exclude },
    typescript.sys,
    directory,
  );
  return ownFiles(directory, fileNames);
}

export function referencedConfigFile(projectDirectory: string, reference: unknown): string {
  const target = path.resolve(projectDirectory, textOf(fieldOf(reference, 'path')));
  return path.extname(target) === '.json' ? target : path.join(target, PROJECT_TSCONFIG);
}

export function referencedTsconfigs(
  configFile: string,
  config: unknown = readJsonc(configFile),
): string[] {
  return listOf(fieldOf(config, 'references'))
    .map((reference) => referencedConfigFile(path.dirname(configFile), reference))
    .filter((file) => existsSync(file));
}

export function isSolutionTsconfig(config: unknown): boolean {
  return (
    listOf(fieldOf(config, 'references')).length > 0 &&
    fieldOf(config, 'compilerOptions') === undefined &&
    fieldOf(config, 'include') === undefined &&
    listOf(fieldOf(config, 'files')).length === 0
  );
}

const PROJECT_CONFIG = /(?:^|\/)tsconfig\.json$/u;

function referencedConfigs(projectRoot: string, config: string): string[] {
  return referencedTsconfigs(path.join(projectRoot, config)).map((file) =>
    path.relative(projectRoot, file).split(path.sep).join('/'),
  );
}

export function projectTsconfigs(
  projectRoot: string,
  files: readonly string[],
  hiddenFile?: (file: string) => boolean,
): string[] {
  const isHidden = hiddenFile ?? (() => false);
  const found = new Set(
    files.filter(
      (file) => PROJECT_CONFIG.test(file) && !DEPENDENCY_FOLDER_PATH.test(file) && !isHidden(file),
    ),
  );
  for (const config of found) {
    for (const referenced of referencedConfigs(projectRoot, config)) {
      found.add(referenced);
    }
  }
  return [...found].toSorted();
}

export function checksJavascript(configFile: string): boolean {
  return parsedTsconfig(configFile).options.checkJs === true;
}

const NEWEST_LIB = 'esnext';
const LIB_FILE = /^lib\.(.+)\.d\.ts$/u;

export function libNames(configFile: string): string[] | undefined {
  const libs = parsedTsconfig(configFile).options.lib?.map((lib) =>
    path.basename(lib).replace(LIB_FILE, '$1'),
  );
  return libs?.includes(NEWEST_LIB) === true
    ? textsOf(writtenLibs(readJsonc(configFile), configFile)).map((lib) => lib.toLowerCase())
    : libs;
}

const NO_INPUTS = 18003;

export function tsconfigProblems(configFile: string): string[] {
  const typescript = typescriptCompiler();
  const { error } = typescript.readConfigFile(configFile, (name) => typescript.sys.readFile(name));
  const problems =
    error === undefined
      ? parsedTsconfig(configFile).errors.filter(({ code }) => code !== NO_INPUTS)
      : [error];
  return problems.map((problem) =>
    typescript.flattenDiagnosticMessageText(problem.messageText, '\n'),
  );
}
