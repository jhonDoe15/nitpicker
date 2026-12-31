import type TypeScript from 'typescript';
import path from 'node:path';
import { typescriptApi } from '../../../adapters/typed/typescript-program.mts';
import { parsedByOlderApi } from '../../../typescript-api/older-config/older-config.mts';

const NO_INPUT_CODES = new Set([18002, 18003]);

const ts = typescriptApi();

export function parsedConfig(absoluteConfig: string): TypeScript.ParsedCommandLine {
  const config = ts.readConfigFile(absoluteConfig, (fileName) => ts.sys.readFile(fileName));
  if (config.error) {
    throw new Error(ts.flattenDiagnosticMessageText(config.error.messageText, '\n'));
  }
  const parsed = parsedByOlderApi(ts, config.config, { directory: path.dirname(absoluteConfig) });
  const errors = parsed.errors.filter(({ code }) => !NO_INPUT_CODES.has(code));
  if (errors.length > 0) {
    throw new Error(
      errors.map((error) => ts.flattenDiagnosticMessageText(error.messageText, '\n')).join('\n'),
    );
  }
  return parsed;
}
