import { readFileSync } from 'node:fs';
import path from 'node:path';
import type { parseForESLint } from '@typescript-eslint/parser';
import {
  type EngineFinding,
  isParseFailure,
} from '../../../../../../shared/engine/engine-rows.mts';
import { decodedText } from '../../../../../../shared/source-text/encoding/marked-text.mts';

export type ReadSource = (filename: string) => string;

function readSource(filename: string): string {
  return decodedText(readFileSync(filename));
}

type Source = { readonly text: string } | { readonly unreadable: unknown };

function sourceOf(filename: string, read: ReadSource): Source {
  try {
    return { text: read(filename) };
  } catch (error) {
    return { unreadable: error };
  }
}

type Parse = typeof parseForESLint;

function parserRefuses(parse: Parse, filename: string, read: ReadSource): boolean {
  const source = sourceOf(filename, read);
  if ('unreadable' in source) {
    return false;
  }
  try {
    parse(source.text, { filePath: filename });
    return false;
  } catch {
    return true;
  }
}

/**
 * The files the engine refused that the typescript-eslint parser refuses too, with the engine's reason. The parser
 * is imported only when the engine refused a file: the ESLint runner imports this module and must load no ESLint
 * package up front.
 */
export async function refusedByEveryParser(
  projectRoot: string,
  findings: readonly EngineFinding[],
  read: ReadSource = readSource,
): Promise<ReadonlyMap<string, string>> {
  const unparsed = new Map(
    findings.filter(isParseFailure).map(({ file, message }) => [file, message]),
  );
  if (unparsed.size === 0) {
    return unparsed;
  }
  const { parseForESLint: parse } = await import('@typescript-eslint/parser');
  return new Map(
    [...unparsed].filter(([file]) => parserRefuses(parse, path.join(projectRoot, file), read)),
  );
}

export function refusedLine(file: string): string {
  return `nitpicker: ${file} does not parse, so none of nitpicker's own rules runs on it\n`;
}
