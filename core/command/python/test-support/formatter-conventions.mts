import { commit } from '../../../diff/git/test-support/git-repository.mts';
import { writeFiles } from '../../../diff/git/test-support/fixture-files.mts';
import type { FakeCall } from '../../test-support/fixture-types.mts';

type PythonRepository = (files?: Readonly<Record<string, string>>) => string;

export const FOLLOWED_CHECKS: readonly (readonly string[])[] = [
  ['--check', '--line-length', '120', '--target-version', 'py38', '.'],
  ['--check', '--line-length', '120', '--target-version', 'py38', '.'],
];

export function conventionsChange(pythonRepository: PythonRepository): string {
  const wide = [110, 115].map((width) => `x = ${'a'.repeat(width - 4)}\n`).join('');
  const root = pythonRepository({
    'pyproject.toml': '[project]\nname = "demo"\nversion = "0.1.0"\n\n[tool.black]\n',
    'src/demo/wide.py': wide,
  });
  writeFiles(root, { 'src/demo/b.py': 'x = 1\n' });
  commit(root, 'change');
  return root;
}

export function formatterChecks(calls: readonly FakeCall[]): string[][] {
  return calls
    .filter(({ tool, args }) => tool === 'black' && args[0] === '--check')
    .map(({ args }) => [...args.slice(0, 1), ...args.slice(3)]);
}
