import { commit } from '../../../diff/git/test-support/git-repository.mts';
import { writeFiles } from '../../../diff/git/test-support/fixture-files.mts';
import type { FakeCall } from '../../test-support/fixture-types.mts';

type PythonRepository = (files?: Readonly<Record<string, string>>) => string;

const CHECK_FLAG = '--check';
const FOLLOWED_CHECK = [CHECK_FLAG, '--line-length', '120', '--target-version', 'py38', '.'];
const WIDE_LINES = [110, 115];
const ASSIGNMENT_PREFIX = 'x = ';
const KEPT_LEADING_ARGUMENTS = 1;
const DROPPED_THROUGH = 3;

export const FOLLOWED_CHECKS: readonly (readonly string[])[] = [FOLLOWED_CHECK, FOLLOWED_CHECK];

export function conventionsChange(pythonRepository: PythonRepository): string {
  const wide = WIDE_LINES.map(
    (width) => `${ASSIGNMENT_PREFIX}${'a'.repeat(Math.max(0, width - ASSIGNMENT_PREFIX.length))}\n`,
  ).join('');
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
    .filter(({ tool, args }) => tool === 'black' && args[0] === CHECK_FLAG)
    .map(({ args }) => [...args.slice(0, KEPT_LEADING_ARGUMENTS), ...args.slice(DROPPED_THROUGH)]);
}
