import { describe, expect, it } from 'vitest';
import {
  CLIPPY_GROUPS,
  OUTSIDE_ENTRY_POINTS,
  OUTSIDE_TESTS,
  PEDANTIC_OFF,
  RESTRICTION_ON,
  clippyGroupOf,
  clippyGroups,
  clippyLintFlags,
} from './clippy-lints.mts';
import { parseClippyHelp } from './clippy-lint-snapshot.mts';

describe('the clippy lint set', () => {
  it('turns off only pedantic lints and turns on only restriction lints of the snapshot', () => {
    expect(Object.keys(PEDANTIC_OFF).filter((lint) => clippyGroupOf(lint) !== 'pedantic')).toEqual(
      [],
    );
    expect(
      Object.keys(RESTRICTION_ON).filter((lint) => clippyGroupOf(lint) !== 'restriction'),
    ).toEqual([]);
  });

  it('scopes only lints it turns on', () => {
    const on = Object.keys(RESTRICTION_ON);

    expect(
      [...OUTSIDE_TESTS, ...OUTSIDE_ENTRY_POINTS].filter((lint) => !on.includes(lint)),
    ).toEqual([]);
  });

  it('passes the groups first, then the lints it turns off and on', () => {
    const flags = clippyLintFlags();

    expect(flags.slice(0, 4)).toEqual(['-W', 'clippy::all', '-W', 'clippy::pedantic']);
    expect(flags.indexOf('clippy::doc_markdown')).toBeGreaterThan(3);
    expect(flags[flags.indexOf('clippy::doc_markdown') - 1]).toBe('-A');
    expect(flags[flags.indexOf('clippy::unwrap_used') - 1]).toBe('-W');
    expect(CLIPPY_GROUPS).toEqual(['all', 'pedantic']);
  });

  it('knows the group of every lint in the snapshot', () => {
    const groups = new Set(clippyGroups().values());

    expect(clippyGroups().size).toBeGreaterThan(700);
    expect(groups.has('unknown')).toBe(false);
    expect(clippyGroupOf('needless_return')).toBe('style');
  });
});

describe('parseClippyHelp', () => {
  it('reads each lint with the group that lists it', () => {
    const help = [
      'Lint checks provided by plugins loaded by this crate:',
      '                   clippy::unwrap-used  allow  checks for unwrap',
      '               clippy::needless-return  warn   checks for return',
      '                   clippy::new-lint-x  allow  not grouped',
      'Lint groups provided by plugins loaded by this crate:',
      '                       clippy::all  clippy::needless-return',
      '               clippy::restriction  clippy::unwrap-used',
      '                     clippy::style  clippy::needless-return',
    ].join('\n');

    expect(parseClippyHelp(help)).toEqual([
      { name: 'needless_return', group: 'style' },
      { name: 'new_lint_x', group: 'unknown' },
      { name: 'unwrap_used', group: 'restriction' },
    ]);
  });
});
