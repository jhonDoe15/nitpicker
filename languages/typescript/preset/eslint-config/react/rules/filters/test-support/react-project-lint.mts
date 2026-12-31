import { ESLint } from 'eslint';
import { mkdirSync, mkdtempSync, rmSync, symlinkSync, writeFileSync } from 'node:fs';
import { writeFile } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import path from 'node:path';
import parser from '@typescript-eslint/parser';
import { fieldOf } from '../../../../../../../../shared/values/readers.mts';
import { jsonFile } from '../../../../../../../../shared/values/json/json-file.mts';
import { reactPolicy } from '../../../test-support/react-policy.mts';
import { lintTextOnEngine } from '../../../../../eslint-plugin/test-support/engine-cases/asked/asked-lint.mts';

const nodeModules = path.resolve(import.meta.dirname, '../../../../../../../../node_modules');

const compilerOptions = {
  strict: true,
  jsx: 'react-jsx',
  module: 'ESNext',
  moduleResolution: 'Bundler',
  target: 'ES2022',
  lib: ['ES2022', 'DOM'],
  types: [],
};

export type ProjectLint = (code: string) => Promise<string[]>;
export type ProjectReport = { readonly rule: string; readonly message: string };

export function reactProject(dependencies: Readonly<Record<string, string>>): string {
  const root = mkdtempSync(path.join(tmpdir(), 'nitpicker-react-filters-'));
  mkdirSync(path.join(root, 'src'));
  writeFileSync(path.join(root, 'placeholder.ts'), 'export {};');
  symlinkSync(nodeModules, path.join(root, 'node_modules'));
  writeFileSync(path.join(root, 'package.json'), JSON.stringify({ name: 'app', dependencies }));
  writeFileSync(
    path.join(root, 'tsconfig.json'),
    JSON.stringify({ compilerOptions, include: ['placeholder.ts', 'src'] }),
  );
  return root;
}

export function removeReactProject(root: string): void {
  rmSync(root, { recursive: true, force: true });
}

export async function reactProjectReports(
  root: string,
  react: object = {},
): Promise<(code: string) => Promise<ProjectReport[]>> {
  const parserOptions = { projectService: true, tsconfigRootDir: root };
  const dependencies = fieldOf(jsonFile(path.join(root, 'package.json')), 'dependencies');
  const eslint = new ESLint({
    cwd: root,
    overrideConfigFile: true,
    overrideConfig: [
      { files: ['**/*.tsx'], languageOptions: { parser, parserOptions } },
      ...(await reactPolicy({ manifest: { dependencies }, policy: { react } })),
    ],
  });
  return async (code) => {
    const filename = path.join(root, 'src/panel.tsx');
    await writeFile(filename, code);
    const messages = await lintTextOnEngine(eslint, { cwd: root, code, filename });
    return messages.map(({ ruleId, message }) => ({ rule: ruleId ?? message, message }));
  };
}

export async function reactProjectLint(root: string, react: object = {}): Promise<ProjectLint> {
  const reports = await reactProjectReports(root, react);
  return async (code) => (await reports(code)).map(({ rule }) => rule);
}
