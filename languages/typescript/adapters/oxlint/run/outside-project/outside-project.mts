import path from 'node:path';
import type TypeScript from 'typescript';
import {
  type EngineFinding,
  isOutsideProject,
} from '../../../../../../shared/engine/engine-rows.mts';
import { typescriptApi } from '../../../typed/typescript-program.mts';

export type AnsweredOutside = (file: string) => boolean;

function none(): boolean {
  return false;
}

function configRoots(configPath: string, ts: typeof TypeScript): ReadonlySet<string> | undefined {
  const read = ts.readConfigFile(configPath, (file) => ts.sys.readFile(file));
  if (read.error !== undefined) {
    return undefined;
  }
  const directory = path.dirname(configPath);
  const parsed = ts.parseJsonConfigFileContent(
    read.config,
    ts.sys,
    directory,
    undefined,
    configPath,
  );
  return new Set(parsed.fileNames.map((file) => path.resolve(file)));
}

export function answeredOutside(
  {
    projectRoot,
    projectConfigPath,
  }: { projectRoot: string; projectConfigPath: string | undefined },
  findings: readonly EngineFinding[],
  ts: () => typeof TypeScript = typescriptApi,
): AnsweredOutside {
  const outside = new Set(findings.filter(isOutsideProject).map(({ file }) => file));
  if (projectConfigPath === undefined || outside.size === 0) {
    return none;
  }
  const roots = configRoots(projectConfigPath, ts());
  return roots === undefined
    ? none
    : (file) => outside.has(file) && !roots.has(path.resolve(projectRoot, file));
}
