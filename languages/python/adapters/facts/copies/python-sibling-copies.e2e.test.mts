import { describe, expect, it } from 'vitest';
import {
  type Files,
  type Options,
  MANAGE,
  rows,
  useFactsFindings,
} from '../test-support/facts-findings.mts';

const pythonE2eEnabled = process.env['NITPICKER_PYTHON_E2E'] === '1';
const findingsOf = useFactsFindings();

const TOTAL = [
  'def total(items, rate):',
  '    subtotal = sum(item.price * item.count for item in items)',
  '    discount = subtotal * rate if subtotal > 100 else 0',
  '    return round(subtotal - discount, 2)',
  '',
].join('\n');
const EDITED_TOTAL = TOTAL.replace(
  'round(subtotal - discount, 2)',
  'round(subtotal - discount, 3)',
);

describe.skipIf(!pythonE2eEnabled)('sibling-copy-edit over the base facts', () => {
  const siblingEdits = (files: Files, options?: Options) =>
    findingsOf('sibling-copy-edit', files, options).map(({ path, identity }) => [path, identity]);

  it('reports an edit to one of two copies that leaves the other as it was', () => {
    const base = { 'src/shop/a.py': TOTAL, 'src/shop/b.py': TOTAL };

    expect(
      siblingEdits({ 'src/shop/a.py': EDITED_TOTAL, 'src/shop/b.py': TOTAL }, { base }),
    ).toEqual([['src/shop/a.py', 'sibling-copy:total']]);
    expect(siblingEdits({ 'src/shop/a.py': EDITED_TOTAL, 'src/shop/b.py': TOTAL })).toEqual([]);
    expect(
      siblingEdits({ 'src/shop/a.py': EDITED_TOTAL, 'src/shop/b.py': EDITED_TOTAL }, { base }),
    ).toEqual([]);
  });

  it('follows a moved file to its base copy', () => {
    const base = { 'src/shop/old.py': TOTAL, 'src/shop/b.py': TOTAL };
    const head = { 'src/shop/a.py': EDITED_TOTAL, 'src/shop/b.py': TOTAL };

    expect(siblingEdits(head, { base })).toEqual([]);
    expect(siblingEdits(head, { base, moves: [['src/shop/old.py', 'src/shop/a.py']] })).toEqual([
      ['src/shop/a.py', 'sibling-copy:total'],
    ]);
  });
});

describe.skipIf(!pythonE2eEnabled)('copy scope', () => {
  const COMMAND = `class Command:\n${TOTAL.replace('def total(', 'def handle(self, ')
    .split('\n')
    .map((line) => (line === '' ? line : `    ${line}`))
    .join('\n')}`;
  const siblingRows = (head: Files, base: Files) =>
    rows(findingsOf('sibling-copy-edit', head, { base }));
  const base = {
    'src/blog/__init__.py': '',
    'src/blog/a.py': TOTAL,
    'src/blog/cmd.py': COMMAND,
    'src/shop/__init__.py': '',
    'src/shop/a.py': TOTAL,
    'src/shop/cmd.py': COMMAND,
  };
  const head = { ...base, 'src/shop/cmd.py': COMMAND.replace('2)', '3)') };

  it('compares sibling copies across the packages of one distribution', () => {
    expect(siblingRows({ ...head, 'src/shop/a.py': EDITED_TOTAL }, base)).toEqual([
      ['sibling-copy-edit', 'src/shop/a.py', 'sibling-copy:total'],
      ['sibling-copy-edit', 'src/shop/cmd.py', 'sibling-copy:Command'],
    ]);
  });

  it('skips the names Django requires in a Django application', () => {
    expect(siblingRows({ ...head, 'manage.py': MANAGE }, { ...base, 'manage.py': MANAGE })).toEqual(
      [],
    );
  });

  it('keeps sibling copies within a distribution, and duplicates across them', () => {
    const PYPROJECT = '[project]\nname = "part"\nversion = "1"\n';
    const parts = {
      'src/one/pyproject.toml': PYPROJECT,
      'src/one/a.py': TOTAL,
      'src/two/pyproject.toml': PYPROJECT,
      'src/two/a.py': TOTAL,
      'src/one/main.py': 'from one.a import total\n\nprint(total([], 0))\n',
      'src/two/main.py': 'from two.a import total\n\nprint(total([], 0))\n',
    };

    expect(siblingRows({ ...parts, 'src/one/a.py': EDITED_TOTAL }, parts)).toEqual([]);
    expect(rows(findingsOf('duplicate-definition', parts))).toEqual([
      ['duplicate-definition', 'src/one/a.py', 'duplicate:total'],
      ['duplicate-definition', 'src/two/a.py', 'duplicate:total'],
    ]);
  });
});
