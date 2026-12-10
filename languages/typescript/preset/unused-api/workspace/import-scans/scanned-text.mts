import { readFileSync } from 'node:fs';
import { typescriptApi } from '../../../../adapters/typed/typescript-program.mts';
import { fieldOf, textOf as groupText } from '../../../../../../shared/values/readers.mts';

export type Scanned = {
  readonly imports: readonly string[];
  readonly reexports: boolean;
};

const ts = typescriptApi();
const REEXPORTING = /\bexport\s*(?:\*|\{|=|default\s+[\w$.]+\s*(?:;|$))/mu;
const TEMPLATE_LOAD = /\b(?:import|require)\s*\(\s*`([^`$]*)/gu;
const MISSING_FILE = 'ENOENT';

export function textOf(file: string): string | undefined {
  try {
    return readFileSync(file, 'utf8');
  } catch (error) {
    if (fieldOf(error, 'code') === MISSING_FILE) {
      return undefined;
    }
    throw error;
  }
}

/** The module names a file's text loads and whether it re-exports; the engine's `typescript-import-scan` ports it. */
export function scannedText(text: string): Scanned {
  const { importedFiles } = ts.preProcessFile(text, true, true);
  const templates = [...text.matchAll(TEMPLATE_LOAD)].map((match) => groupText(match[1]));
  return {
    imports: [...importedFiles.map(({ fileName }) => fileName), ...templates],
    reexports: REEXPORTING.test(text),
  };
}
