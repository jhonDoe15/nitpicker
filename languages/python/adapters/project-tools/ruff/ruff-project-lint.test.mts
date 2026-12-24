import { describe, expect, it } from 'vitest';
import { layoutGlobals, mergeTables, projectLint } from './ruff-project-lint.mts';

const roots = { policyRoot: '/head', projectRoot: '/snapshot' };

describe('the lint tables of a project ruff config', () => {
  it('anchors paths at the config they come from and carries the global settings', () => {
    const chain = [
      {
        file: '/head/app/ruff.toml',
        table: {
          exclude: ['gen', 'gen/*.py', '!keep/a.py', '/abs/x.py', 1],
          'extend-exclude': ['!old'],
          src: ['lib', '/abs/src'],
          'namespace-packages': ['ns'],
          'indent-width': 2,
          'per-file-target-version': { 'scripts/*.py': 'py38' },
          lint: { exclude: ['a/b.py'], 'flake8-quotes': { inline: 'single' }, select: ['E'] },
        },
      },
      {
        file: '/head/base/ruff.toml',
        table: {
          'line-length': 90,
          'indent-width': 8,
          'flake8-quotes': { inline: 'double', multiline: 'double' },
          'per-file-target-version': 'none',
        },
      },
    ];

    expect(projectLint(chain, roots)).toEqual({
      options: { 'flake8-quotes': { inline: 'single', multiline: 'double' } },
      globals: {
        'line-length': 90,
        'indent-width': 2,
        src: ['/snapshot/app/lib', '/abs/src'],
        'namespace-packages': ['/snapshot/app/ns'],
        'per-file-target-version': { '/snapshot/app/scripts/*.py': 'py38' },
      },
      exclude: ['gen', '/snapshot/app/gen/*.py', '!/snapshot/app/keep/a.py', '/abs/x.py', '!old'],
      lintExclude: ['/snapshot/app/a/b.py'],
    });
  });

  it('joins lists only when asked to', () => {
    const winner = { a: ['x'], b: { c: ['y'] }, d: ['z'], e: 1 };
    const other = { a: ['w', 'x'], b: { c: ['v'], keep: true }, d: 'text', e: ['u'] };

    expect(mergeTables(winner, other, { joinLists: true })).toEqual({
      a: ['w', 'x'],
      b: { c: ['v', 'y'], keep: true },
      d: ['z'],
      e: 1,
    });
    expect(mergeTables(winner, other, { joinLists: false })).toEqual({
      a: ['x'],
      b: { c: ['y'], keep: true },
      d: ['z'],
      e: 1,
    });
  });

  it('keeps only the layout globals', () => {
    expect(layoutGlobals({ src: ['a'], 'indent-width': 2, 'line-length': 90 })).toEqual({
      src: ['a'],
      'indent-width': 2,
    });
  });
});
