import { existsSync, readFileSync } from 'node:fs';
import path from 'node:path';

export type ErrorProneInputs = {
  readonly sources: readonly string[];
  readonly modulePath: readonly string[];
};

function linesOf(file: string): string[] {
  return readFileSync(file, 'utf8')
    .split(/\r\n|\r|\n/u)
    .filter((line) => line !== '');
}

export function errorProneInputs(argumentsFile: string): ErrorProneInputs {
  const engineSources = `${argumentsFile}.engine-sources.txt`;
  if (existsSync(engineSources)) {
    const modules = `${argumentsFile}.engine-modulepath.txt`;
    return {
      sources: linesOf(engineSources),
      modulePath: existsSync(modules) ? linesOf(modules) : [],
    };
  }
  const lines = linesOf(argumentsFile);
  const flag = lines.indexOf('--module-path');
  const modulePath = flag === -1 ? undefined : lines[flag + 1];
  return {
    sources: lines,
    modulePath: modulePath === undefined ? [] : modulePath.split(path.delimiter),
  };
}
