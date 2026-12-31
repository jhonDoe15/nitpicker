import { readFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';
import { readRuffSnapshot } from './ruff-entries.mts';
import { isOlderVersion, isPresetRule } from './ruff-selection.mts';

const PINNED_RUFF = /^ruff==(\S+)$/mu;

describe('the ruff snapshot of the rule reference', () => {
  it('comes from the ruff the Python e2e suite pins', () => {
    const constraints = readFileSync(
      new URL('../../../.github/python-e2e-constraints.txt', import.meta.url),
      'utf8',
    );

    expect(readRuffSnapshot().version).toBe(PINNED_RUFF.exec(constraints)?.[1]);
  });

  it('pins every engine crate to the release used by the preset', () => {
    const manifest = readFileSync(new URL('../../../engine/Cargo.toml', import.meta.url), 'utf8');
    const releases: Readonly<Record<string, string>> = { '0.17.7': '0.0.24' };
    const version = releases[readRuffSnapshot().version];
    expect(version).toBeDefined();
    const crates = manifest
      .split('\n')
      .filter((line) => line.startsWith('ruff_'))
      .sort();
    expect(crates).toEqual(
      ['ruff_python_ast', 'ruff_python_parser', 'ruff_text_size'].map(
        (name) => `${name} = "=${String(version)}"`,
      ),
    );
  });

  it('holds only rules the ruff config of the preset selects', () => {
    expect(readRuffSnapshot().rules.filter(({ code }) => !isPresetRule(code))).toEqual([]);
  });
});

describe('the safe fixes of the ruff snapshot', () => {
  const safeFix = (code: string) =>
    readRuffSnapshot().rules.find((rule) => rule.code === code)?.safeFix === true;

  it('marks the rules whose fix ruff applies by default, and not an unsafe fix or no fix', () => {
    expect(safeFix('F401')).toBe(true);
    expect(safeFix('B013')).toBe(true);
    expect(safeFix('F841')).toBe(false);
    expect(safeFix('ARG001')).toBe(false);
  });
});

describe('isOlderVersion', () => {
  it('compares dotted versions part by part as numbers', () => {
    expect(isOlderVersion('0.16.8', '0.16.10')).toBe(true);
    expect(isOlderVersion('0.16.10', '0.16.8')).toBe(false);
    expect(isOlderVersion('0.16.8', '0.16.8')).toBe(false);
    expect(isOlderVersion('0.16', '0.16.1')).toBe(true);
  });
});

describe('isOlderVersion with versions of different lengths', () => {
  it.each([
    ['1.0.1', '1.0', false],
    ['1.0', '1.0.1', true],
    ['1.2', '1.1.5', false],
    ['1.0.0', '1.1', true],
  ])('compares %s with %s', (left, right, older) => {
    expect(isOlderVersion(left, right)).toBe(older);
  });
});
