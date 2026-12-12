import { existsSync, readFileSync } from 'node:fs';
import path from 'node:path';

const CONDA_NAME = /^name:\s*['"]?([^\s'"#]+)/m;

export function condaFile(projectRoot: string): string | undefined {
  const yml = path.join(projectRoot, 'environment.yml');
  const yaml = path.join(projectRoot, 'environment.yaml');
  return [yml, yaml].find((candidate) => existsSync(candidate));
}

export function condaEnvironmentName(file: string): string | undefined {
  return CONDA_NAME.exec(readFileSync(file, 'utf8'))?.[1];
}
