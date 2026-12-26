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
  clippyLintSnapshot,
  commandOutput,
  parseClippyHelp,
} from './clippy-lints.mts';
import { CARGO_DENY_TOOL, RUST_FORMAT_TOOL } from './rust-config.mts';
import { rustLabels } from './rust-labels.mts';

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
    expect(flags.slice(-2)).toEqual(['--force-warn', 'unreachable_pub']);
  });

  it.each([
    'similar_names',
    'cast_possible_truncation',
    'cast_sign_loss',
    'cast_possible_wrap',
    'cast_precision_loss',
    'case_sensitive_file_extension_comparisons',
    'default_trait_access',
    'verbose_bit_mask',
    'float_cmp',
    'format_collect',
    'struct_excessive_bools',
  ])('turns %s off after the group that holds it', (lint) => {
    const flags = clippyLintFlags();
    const at = flags.indexOf(`clippy::${lint}`);

    expect(flags[at - 1]).toBe('-A');
    expect(at).toBeGreaterThan(flags.indexOf('clippy::pedantic'));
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
      '                   clippy::default  clippy::needless-return',
    ].join('\n');

    expect(parseClippyHelp(help)).toEqual([
      { name: 'needless_return', group: 'style' },
      { name: 'new_lint_x', group: 'unknown' },
      { name: 'unwrap_used', group: 'restriction' },
    ]);
  });
});

describe('clippyLintSnapshot', () => {
  it('writes the clippy version and the lints of clippy-driver as JSON', () => {
    const outputs: Readonly<Record<string, string>> = {
      cargo: 'clippy 0.1.90 (abc 2026-01-01)\n',
      'clippy-driver': '    clippy::todo  allow  x\n    clippy::restriction  clippy::todo\n',
    };

    const text = clippyLintSnapshot((program) => outputs[program] ?? '');

    expect(text).toBe(
      `${JSON.stringify({ version: '0.1.90', lints: [{ name: 'todo', group: 'restriction' }] }, undefined, 2)}\n`,
    );
  });

  it('writes an unknown version when cargo clippy names none', () => {
    expect(clippyLintSnapshot(() => '')).toBe(
      `${JSON.stringify({ version: 'unknown', lints: [] }, undefined, 2)}\n`,
    );
  });
});

describe('commandOutput', () => {
  it('returns the output of a command that exits 0 and fails one that does not', () => {
    expect(commandOutput(process.execPath, ['-e', "process.stdout.write('out')"])).toBe('out');
    expect(() =>
      commandOutput(process.execPath, ['-e', "process.stderr.write('bad'); process.exit(3)"]),
    ).toThrow(
      new Error(`${process.execPath} -e process.stderr.write('bad'); process.exit(3) failed: bad`),
    );
  });
});

describe('rustLabels', () => {
  it('labels a clippy lint by the lint, else by its group, else as maintainability', () => {
    expect(
      ['unwrap_used', 'box_collection', 'needless_return', 'not_a_lint'].map((rule) =>
        rustLabels('clippy', rule),
      ),
    ).toEqual([['reliability'], ['performance'], ['style'], ['maintainability']]);
  });

  it('labels a rustc lint by the lint, else as maintainability, and no other tool', () => {
    expect([
      rustLabels('rustc', 'unreachable_code'),
      rustLabels('rustc', 'non_snake_case'),
      rustLabels(RUST_FORMAT_TOOL, 'format'),
    ]).toEqual([['bug'], ['maintainability'], undefined]);
  });

  it('labels a cargo-deny finding by its code, else as maintainability', () => {
    expect([
      rustLabels(CARGO_DENY_TOOL, 'vulnerability'),
      rustLabels(CARGO_DENY_TOOL, 'license-not-encountered'),
    ]).toEqual([['security'], ['maintainability']]);
  });
});
