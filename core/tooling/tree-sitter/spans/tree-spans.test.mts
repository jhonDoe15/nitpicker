import { describe, expect, it } from 'vitest';
import { writeFiles } from '../../../diff/git/test-support/fixture-files.mts';
import { useGitFixtures } from '../../../diff/git/test-support/git-repository.mts';
import { fieldOf, textOf } from '../../../../shared/values/readers.mts';
import { treeSpans } from './tree-spans.mts';

const { temporaryRoot } = useGitFixtures();

function spansIn(grammar: 'go', lines: readonly string[]): string[] {
  const root = temporaryRoot('nitpicker-tree-spans-');
  const file = `source.${grammar}`;
  writeFiles(root, { [file]: `${lines.join('\n')}\n` });
  const entries = treeSpans(grammar)({ root, files: ['gone', file], environment: {} });
  return entries.map(
    (entry) =>
      `${textOf(fieldOf(entry, 'name'))} ${String(fieldOf(entry, 'start'))}-${String(fieldOf(entry, 'end'))}`,
  );
}

describe('the functions of a Go file', () => {
  it('names functions, and methods after their receiver', () => {
    expect(
      spansIn('go', [
        'package shop',
        'func Total() int {',
        '\treturn sum(func() int { return 1 })',
        '}',
        'func (s *Stack[T]) Push(item T) {',
        '}',
        'func (Bare) Run() {}',
        'type Runner interface { Run() }',
      ]),
    ).toEqual(['Total 2-4', 'Stack.Push 5-6', 'Bare.Run 7-7']);
  });

  it('names a function in a package variable after the variable', () => {
    expect(
      spansIn('go', [
        'package shop',
        'var limit = 3',
        'var handlers = map[string]func(){',
        '\t"a": func() {},',
        '}',
        'var (',
        '\tfirst, second = 2, func() {}',
        ')',
      ]),
    ).toEqual(['handlers 3-5', 'first, second 7-7']);
  });
});
