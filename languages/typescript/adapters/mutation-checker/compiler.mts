import type TypeScript from 'typescript';
import path from 'node:path';
import { typescriptApi } from '../typed/typescript-program.mts';
import { parsedByOlderApi } from '../../typescript-api/older-config/older-config.mts';
import { appendAll } from '../../../../shared/lists/lists.mts';

const ts = typescriptApi();

const NO_INPUT_CODES = new Set([18002, 18003]);

function readCompilerConfig(configPath: string): TypeScript.ParsedCommandLine {
  const file = path.resolve(configPath);
  const read = ts.readConfigFile(file, (name) => ts.sys.readFile(name));
  if (read.error !== undefined) {
    throw new Error(ts.flattenDiagnosticMessageText(read.error.messageText, '\n'));
  }
  const config = parsedByOlderApi(ts, read.config, {
    directory: path.dirname(file),
    configPath: file,
    added: { noCheck: false, noEmit: true },
  });
  const errors =
    config.fileNames.length === 0
      ? config.errors.filter(({ code }) => !NO_INPUT_CODES.has(code))
      : config.errors;
  if (errors.length > 0) {
    throw new Error(
      errors.map((error) => ts.flattenDiagnosticMessageText(error.messageText, '\n')).join('\n'),
    );
  }
  return config;
}

export function readCompilerConfigs(configPath: string): TypeScript.ParsedCommandLine[] {
  const pending = [path.resolve(configPath)];
  const configs = new Map<string, TypeScript.ParsedCommandLine>();
  for (const file of pending) {
    if (configs.has(file)) {
      continue;
    }
    const config = readCompilerConfig(file);
    configs.set(file, config);
    appendAll(pending, (config.projectReferences ?? []).map(ts.resolveProjectReferencePath));
  }
  return [...configs.values()];
}
