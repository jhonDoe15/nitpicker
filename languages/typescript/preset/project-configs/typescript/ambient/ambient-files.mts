import { mkdirSync, readFileSync, renameSync, statSync } from 'node:fs';
import path from 'node:path';
import { AMBIENT_FILES_VARIABLE } from '../../../../../../shared/engine/ambient-files/ambient-files-folder.mts';
import { hash } from '../../../../../../shared/rules/finding-parts.mts';
import { writeLines } from '../../../../../../shared/filesystem.mts';
import type { Environment } from '../../../../../../shared/processes/environment.mts';
import { valueOr } from '../../../../../../shared/values/attempt/attempt.mts';
import { parseJson } from '../../../../../../shared/values/readers.mts';
import { isAmbientStatement } from '../../../../typescript-api/ambient-statement.mts';
import { lazyTypeScriptApi } from '../../../../typescript-api/lazy-typescript-api.mts';
import { configFileNames } from '../../../modules/tsconfig-files.mts';

const DECLARATION_FILE = /\.d\.[cm]?ts$/u;

const AMBIENT_BLOCK = /^declare\s+(?:global\b|module\s+['"])/mu;

const MODULE_WORD = /\b(?:import|export)\b/u;

function isAmbientDeclaration(file: string, text: string): boolean {
  if (!MODULE_WORD.test(text)) {
    return true;
  }
  const ts = lazyTypeScriptApi();
  const source = ts.createSourceFile(file, text, ts.ScriptTarget.Latest, false);
  return (
    !ts.isExternalModule(source) ||
    source.statements.some((statement) => isAmbientStatement(ts, statement))
  );
}

function isAmbient(file: string): boolean {
  const text = readFileSync(file, 'utf8');
  return DECLARATION_FILE.test(file) ? isAmbientDeclaration(file, text) : AMBIENT_BLOCK.test(text);
}

function sharedList(folder: string, tsconfig: string): string {
  const { size, mtimeNs } = statSync(tsconfig, { bigint: true });
  return path.join(folder, `${hash([tsconfig, String(size), String(mtimeNs)].join('\n'))}.jsonl`);
}

function readList(list: string): readonly string[] | undefined {
  const files = valueOr((): readonly unknown[] => {
    const lines = readFileSync(list, 'utf8').split(/\r?\n/u);
    return lines.filter((line) => line !== '').map((line) => parseJson(line));
  }, undefined);
  return files?.every((file) => typeof file === 'string') === true ? files : undefined;
}

function writeList(list: string, files: readonly string[]): void {
  const part = `${list}.${String(process.pid)}.part`;
  mkdirSync(path.dirname(list), { recursive: true });
  writeLines(part, files, (file) => JSON.stringify(file));
  renameSync(part, list);
}

/**
 * The files a tsconfig includes that declare something without being imported, as absolute paths. The packages of a
 * run share the answer through the run's folder, which is a cache only.
 */
export function ambientFilesOf(tsconfig: string, environment: Environment = {}): readonly string[] {
  const folder = environment[AMBIENT_FILES_VARIABLE];
  const list = folder === undefined ? undefined : sharedList(folder, tsconfig);
  const known = list === undefined ? undefined : readList(list);
  if (known !== undefined) {
    return known;
  }
  const files = configFileNames(tsconfig).filter(isAmbient);
  if (list !== undefined) {
    valueOr(() => {
      writeList(list, files);
    }, undefined);
  }
  return files;
}
