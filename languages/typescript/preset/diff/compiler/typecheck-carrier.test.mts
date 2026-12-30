import { mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterEach, beforeEach, describe, expect, it } from 'vitest';
import { fieldOf } from '../../../../../shared/values/readers.mts';
import { entry } from '../../../entry.mts';
import { applyCompilerVersion } from './compiler-version.mts';
import { withTypecheckCarrier } from './typecheck-carrier.mts';

const TYPECHECK: Parameters<typeof withTypecheckCarrier>[0] = { name: 'typescript-typecheck' };
const carried = withTypecheckCarrier(TYPECHECK, {});

function carrierWith(tools: Readonly<Record<string, Readonly<Record<string, unknown>>>>): unknown {
  return fieldOf(entry.configureAnalyzer(carried, { preset: 'typescript', tools }), 'carriedBy');
}

function presetCarrier(environment: Record<string, string>): unknown {
  const typecheck = entry
    .analyzers({ preset: 'typescript' }, environment)
    .find((analyzer) => fieldOf(analyzer, 'name') === TYPECHECK.name);
  return fieldOf(typecheck, 'carriedBy');
}

describe('which analyzer runs the type check', () => {
  it('is the lint in the preset, unless packages share a compiler server', () => {
    expect([
      presetCarrier({}),
      presetCarrier({ NITPICKER_TYPED_SERVER: '/run/server.sock' }),
    ]).toEqual(['eslint-lint', undefined]);
  });

  it('is the lint, for the type check only', () => {
    expect([
      fieldOf(carried, 'carriedBy'),
      fieldOf(withTypecheckCarrier({ name: 'structure' }, {}), 'carriedBy'),
    ]).toEqual(['eslint-lint', undefined]);
  });

  it('is the type check itself beside a compiler server that packages share', () => {
    const shared = withTypecheckCarrier(TYPECHECK, { NITPICKER_TYPED_SERVER: '/run/server.sock' });

    expect(fieldOf(shared, 'carriedBy')).toBeUndefined();
  });

  it.each([
    ['the project compiler', { typescript: { engine: 'project' } }],
    ['a project config of its own', { typescript: { project: 'tsconfig.app.json' } }],
    ['a lint on ESLint', { eslint: { engine: 'eslint' } }],
  ])('is the type check itself with %s', (_case, tools) => {
    expect([carrierWith({}), carrierWith(tools)]).toEqual(['eslint-lint', undefined]);
  });

  it('is the type check itself with a compiler other than tsrs', () => {
    const analyzer = {
      ...carried,
      memoryScale: { perThousandFilesMegabytes: 1, extensions: ['ts'] },
      createInvocation: () => ({ args: [] }),
    };
    const [other] = applyCompilerVersion(
      [analyzer],
      { tools: { typescript: { compiler: 'tsgo' } } },
      {},
    );

    expect(fieldOf(other, 'carriedBy')).toBeUndefined();
  });
});

describe('the projects whose type check a lint can run', () => {
  let projectRoot = '';
  beforeEach(() => {
    projectRoot = mkdtempSync(path.join(tmpdir(), 'nitpicker-typecheck-carrier-'));
  });
  afterEach(() => {
    rmSync(projectRoot, { recursive: true, force: true });
  });

  it.each([
    ['{ "compilerOptions": { "strict": true } }', true],
    ['{ "compilerOptions": { "module": "amd" } }', false],
  ])('has a config that the engine compiles as it is: %s', (config, expected) => {
    writeFileSync(path.join(projectRoot, 'tsconfig.json'), config);

    expect(carried.carriedIn?.(projectRoot)).toBe(expected);
  });

  it('leaves out one without a config', () => {
    expect(carried.carriedIn?.(projectRoot)).toBe(false);
  });
});

describe('which analyzer runs the coding-standards check', () => {
  const standards = entry
    .analyzers({ preset: 'typescript' }, { NITPICKER_TYPED_SERVER: '/run/server.sock' })
    .filter((analyzer) => fieldOf(analyzer, 'name') === 'coding-standards');

  it.each([
    [{}, 'eslint-lint'],
    [{ typescript: { engine: 'project' } }, 'eslint-lint'],
    [{ eslint: { engine: 'eslint' } }, undefined],
  ])('is the lint, unless that runs on ESLint: %j', (tools, carrier) => {
    const configured = standards.map((analyzer) =>
      entry.configureAnalyzer(analyzer, { preset: 'typescript', tools }),
    );

    expect(configured.map((analyzer) => fieldOf(analyzer, 'carriedBy'))).toEqual([carrier]);
  });
});
