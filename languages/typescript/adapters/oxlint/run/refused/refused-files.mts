import { readFileSync } from 'node:fs';
import path from 'node:path';
import { parseForESLint } from '@typescript-eslint/parser';
import {
  type EngineFinding,
  isParseFailure,
} from '../../../../../../shared/engine/engine-rows.mts';

export type ReadSource = (filename: string) => string;

function readSource(filename: string): string {
  return readFileSync(filename, 'utf8');
}

function parserRefuses(filename: string, read: ReadSource): boolean {
  try {
    parseForESLint(read(filename), { filePath: filename });
    return false;
  } catch {
    return true;
  }
}

export function refusedByEveryParser(
  projectRoot: string,
  findings: readonly EngineFinding[],
  read: ReadSource = readSource,
): ReadonlySet<string> {
  const unparsed = new Set(findings.filter(isParseFailure).map(({ file }) => file));
  return new Set([...unparsed].filter((file) => parserRefuses(path.join(projectRoot, file), read)));
}

export function refusedLine(file: string): string {
  return `nitpicker: ${file} does not parse, so no rule that needs types runs on it\n`;
}
