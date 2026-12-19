import { readFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';
import { parseTomlText } from '../adapters/project-tools/typed/toml-module.mts';
import { readRuffSnapshot } from './ruff-entries.mts';
import { isOlderVersion, isPresetRule } from './ruff-selection.mts';

const PINNED_RUFF = /^ruff==(\S+)$/mu;
const EXACT_VERSION = /^=(\d+\.\d+\.\d+)$/u;

function asRecord(value: unknown): Record<string, unknown> {
  return typeof value === 'object' && value !== null ? (value as Record<string, unknown>) : {};
}

function ruffDependenciesIn(table: unknown): [string, string][] {
  if (typeof table !== 'object' || table === null) {
    return [];
  }
  return Object.entries(table)
    .filter(([name]) => name.startsWith('ruff_'))
    .map(([name, spec]) => {
      if (typeof spec === 'string') {
        return [name, spec];
      }
      if (typeof spec === 'object' && spec !== null && 'version' in spec) {
        return [name, String(spec.version)];
      }
      return [name, ''];
    });
}

function ruffDependencies(manifest: Record<string, unknown>): [string, string][] {
  const tables: unknown[] = [
    manifest['dependencies'],
    manifest['dev-dependencies'],
    manifest['build-dependencies'],
  ];
  const targets = asRecord(manifest['target']);
  for (const target of Object.values(targets)) {
    const table = asRecord(target);
    tables.push(table['dependencies'], table['dev-dependencies'], table['build-dependencies']);
  }
  return tables.flatMap(ruffDependenciesIn);
}

function lockfileRuffVersions(lockfile: Record<string, unknown>): [string, string][] {
  const packages = lockfile['package'];
  if (!Array.isArray(packages)) {
    return [];
  }
  return packages
    .filter(
      (entry): entry is { name: string; version: string } =>
        typeof entry === 'object' &&
        entry !== null &&
        typeof entry.name === 'string' &&
        entry.name.startsWith('ruff_') &&
        typeof entry.version === 'string',
    )
    .map(({ name, version }) => [name, version]);
}

describe('the ruff snapshot of the rule reference', () => {
  it('comes from the ruff the Python e2e suite pins', () => {
    const constraints = readFileSync(
      new URL('../../../.github/python-e2e-constraints.txt', import.meta.url),
      'utf8',
    );

    expect(readRuffSnapshot().version).toBe(PINNED_RUFF.exec(constraints)?.[1]);
  });

  it('holds only rules the ruff config of the preset selects', () => {
    expect(readRuffSnapshot().rules.filter(({ code }) => !isPresetRule(code))).toEqual([]);
  });
});

describe('the engine Ruff crates and CLI pin', () => {
  it('pins every ruff_* crate with an exact version matching Cargo.lock and the CLI pin', () => {
    const manifest = asRecord(
      parseTomlText(readFileSync(new URL('../../../engine/Cargo.toml', import.meta.url), 'utf8')),
    );
    const lockfile = asRecord(
      parseTomlText(readFileSync(new URL('../../../engine/Cargo.lock', import.meta.url), 'utf8')),
    );
    const constraints = readFileSync(
      new URL('../../../.github/python-e2e-constraints.txt', import.meta.url),
      'utf8',
    );
    const ruffMeta = asRecord(asRecord(asRecord(manifest['package'])['metadata'])['ruff']);
    const cliVersion = ruffMeta['cli_version'];
    const crateVersion = ruffMeta['crate_version'];

    expect(cliVersion).toBe(PINNED_RUFF.exec(constraints)?.[1]);
    expect(cliVersion).toBe(readRuffSnapshot().version);
    expect(typeof crateVersion).toBe('string');

    const deps = ruffDependencies(manifest);
    expect(deps.map(([name]) => name).sort()).toEqual([
      'ruff_python_ast',
      'ruff_python_parser',
      'ruff_python_semantic',
      'ruff_text_size',
    ]);
    expect(deps.filter(([, spec]) => EXACT_VERSION.exec(spec)?.[1] !== crateVersion)).toEqual([]);

    const locked = lockfileRuffVersions(lockfile);
    expect(locked.filter(([, version]) => version !== crateVersion)).toEqual([]);
    expect(deps.filter(([name]) => !locked.some(([lockedName]) => lockedName === name))).toEqual(
      [],
    );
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
