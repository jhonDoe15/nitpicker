import { readFileSync } from 'node:fs';
import path from 'node:path';
import type TypeScript from 'typescript';
import type { Environment } from '../../../../../shared/processes/environment.mts';
import { isStrictlyInside } from '../../../../../shared/filesystem.mts';
import { fieldsOf } from '../../../../../shared/values/readers.mts';
import { isAmbientStatement } from '../../../typescript-api/ambient-statement.mts';
import { typescriptApi } from '../../typed/typescript-program.mts';
import { spawnCollected } from '../oxlint-process.mts';
import { collectorSettings } from './collector-settings.mts';
import { CODE_FILE } from '../../../../../shared/patterns/file-patterns.mts';
import { decodedText } from '../../../../../shared/source-text/encoding/marked-text.mts';

const MAX_LISTING_BYTES = 256 * 1024 * 1024;
const GLOBALS_HINT = /\/\/\/|\bdeclare\b|\bmodule\s*["']|\bglobal\s*\{|\bas\s+namespace\b/u;
const LEADING_TRIVIA = String.raw`(?:\s|//.*\n|/\*(?:[^*]|\*(?!/))*\*/)*`;
const MODULE_START = new RegExp(
  String.raw`^${LEADING_TRIVIA}(?:export\b|import\s*(?:type\s*)?["'{*])`,
  'u',
);

export type ProgramListing = {
  readonly files: readonly string[];
  readonly libraryDirectory: string;
};

export async function listProgramFiles({
  stage,
  compiler,
  environment,
  timeoutMs,
}: {
  readonly stage: string;
  readonly compiler: string | undefined;
  readonly environment: Environment;
  readonly timeoutMs: number | undefined;
}): Promise<ProgramListing | undefined> {
  if (compiler === undefined) {
    return undefined;
  }
  const run = await spawnCollected(compiler, ['--project', 'tsconfig.json', '--listFilesOnly'], {
    cwd: stage,
    env: { ...environment, ...collectorSettings(environment) },
    maxBuffer: MAX_LISTING_BYTES,
    timeoutMs,
  });
  if (run.status !== 0 || run.error !== undefined) {
    return undefined;
  }
  const files = run.stdout
    .split(/\r?\n/u)
    .filter((line) => path.isAbsolute(line))
    .map((line) => path.resolve(line));
  return { files, libraryDirectory: path.dirname(compiler) };
}

export function resolvesImports(configPath: string): boolean {
  const ts = typescriptApi();
  const read = ts.readConfigFile(configPath, (file) => ts.sys.readFile(file));
  const parsed = ts.parseJsonConfigFileContent(
    { ...fieldsOf(read.config), include: [], files: [] },
    ts.sys,
    path.dirname(configPath),
  );
  return parsed.options.noResolve !== true;
}

export function globalDeclarationFiles({ files, libraryDirectory }: ProgramListing): string[] {
  const ts = typescriptApi();
  return files.filter(
    (file) =>
      CODE_FILE.test(file) &&
      !isStrictlyInside(libraryDirectory, file) &&
      declaresGlobals(ts, file),
  );
}

function declaresGlobals(ts: typeof TypeScript, file: string): boolean {
  const text = decodedText(readFileSync(file));
  if (!GLOBALS_HINT.test(text) && MODULE_START.test(text)) {
    return false;
  }
  const source = ts.createSourceFile(file, text, ts.ScriptTarget.Latest);
  if (!ts.isExternalModule(source)) {
    return true;
  }
  const references = [
    source.referencedFiles,
    source.typeReferenceDirectives,
    source.libReferenceDirectives,
  ];
  return (
    references.some((list) => list.length > 0) ||
    source.statements.some((statement) => isAmbientStatement(ts, statement))
  );
}
