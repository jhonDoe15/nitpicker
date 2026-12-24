import type TypeScript from 'typescript';
import path from 'node:path';
import { typescriptApi } from '../../../adapters/typed/typescript-program.mts';
import { knownToTypescript7 } from '../../../typescript-api/typescript7-options.mts';

const ts = typescriptApi();

export function parsedConfig(absoluteConfig: string): TypeScript.ParsedCommandLine {
  const config = ts.readConfigFile(absoluteConfig, (fileName) => ts.sys.readFile(fileName));
  if (config.error) {
    throw new Error(ts.flattenDiagnosticMessageText(config.error.messageText, '\n'));
  }
  const parsed = ts.parseJsonConfigFileContent(config.config, ts.sys, path.dirname(absoluteConfig));
  const errors = knownToTypescript7(ts, parsed.errors);
  if (errors.length > 0) {
    throw new Error(
      errors.map((error) => ts.flattenDiagnosticMessageText(error.messageText, '\n')).join('\n'),
    );
  }
  return parsed;
}
