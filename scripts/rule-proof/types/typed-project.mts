import { mkdirSync, writeFileSync } from 'node:fs';
import { insideFolder } from '../../../shared/paths/contained-path.mts';
import type { Case } from '../manifest.mts';

const TYPED_PROJECT = 'tsconfig.rule-proof.json';

const COMPILER_OPTIONS = {
  strict: true,
  target: 'es2022',
  module: 'esnext',
  moduleResolution: 'bundler',
  jsx: 'preserve',
  allowJs: true,
  noEmit: true,
  skipLibCheck: true,
  experimentalDecorators: true,
};
const TYPES_PACKAGE = '@types/';

export function packageFolder(dir: string, name: string): string {
  const folder = insideFolder(insideFolder(dir, 'node_modules', 'case file'), name, 'package');
  mkdirSync(folder, { recursive: true });
  return folder;
}

export function writeTypedProject(dir: string, one: Case, files: readonly string[]): string {
  const types = one.packages
    .filter(({ name }) => name.startsWith(TYPES_PACKAGE))
    .map(({ name }) => name.slice(TYPES_PACKAGE.length));
  const project = insideFolder(dir, TYPED_PROJECT, 'case file');
  const compilerOptions = { ...COMPILER_OPTIONS, types, paths: one.paths };
  writeFileSync(project, JSON.stringify({ compilerOptions, files }));
  return project;
}
