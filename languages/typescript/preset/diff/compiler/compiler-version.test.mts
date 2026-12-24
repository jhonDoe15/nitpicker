import { fieldOf } from '../../../../../shared/values/readers.mts';
import { mkdtempSync, rmSync, statSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterAll, describe, expect, it } from 'vitest';
import { TSRS_VERSION } from '../../../adapters/typed-engine/compiler-binary.mts';
import type { AnalyzerBody } from '../typed/analyzer-types.mts';
import { withSizeScales } from '../memory-scales.mts';
import { applyCompilerVersion } from './compiler-version.mts';

const root = mkdtempSync(path.join(tmpdir(), 'nitpicker-compiler-version-'));
const binary = path.join(root, 'tsrs');
writeFileSync(binary, 'tsrs');

afterAll(() => {
  rmSync(root, { recursive: true, force: true });
});

function analyzer(
  name: string,
  { packaged = true, versioned = true }: { packaged?: boolean; versioned?: boolean } = {},
): AnalyzerBody {
  return {
    name,
    ...(packaged ? { policyFromPackage: true } : {}),
    ...(versioned ? { resolveVersion: () => `${name}@1` } : {}),
    createInvocation: () => ({ args: [] }),
  };
}

function versionsOf(
  analyzers: readonly AnalyzerBody[],
  policy: unknown,
  environment: Readonly<Record<string, string>> = {},
): unknown[] {
  return applyCompilerVersion(analyzers, policy, environment).map(({ resolveVersion }) =>
    resolveVersion?.('.'),
  );
}

const tsrs = { tools: { typescript: { compiler: 'tsrs' } } };
const tsgo = { tools: { typescript: { compiler: 'tsgo' } } };

describe('the compiler part of analyzer versions', () => {
  it('names the tsrs build in the versions of the checks that ask the compiler', () => {
    const analyzers = [
      analyzer('typescript-typecheck'),
      analyzer('custom-rules', { packaged: false }),
    ];

    expect(versionsOf(analyzers, tsrs)).toEqual([
      `typescript-typecheck@1;tsrs@${TSRS_VERSION}`,
      `custom-rules@1;tsrs@${TSRS_VERSION}`,
    ]);
    expect(versionsOf(analyzers, {})).toEqual(versionsOf(analyzers, tsrs));
    expect(versionsOf(analyzers, {}, { TSRS_BINARY: path.join(root, 'missing') })).toEqual([
      'typescript-typecheck@1',
      'custom-rules@1',
    ]);
  });

  it('names the TSRS_BINARY file when that is set, so another build reruns the checks', () => {
    const [version] = versionsOf([analyzer('structure')], tsrs, { TSRS_BINARY: binary });

    const { mtimeMs } = statSync(binary);

    expect(version).toBe(`structure@1;TSRS_BINARY=${binary}@4:${String(mtimeMs)}`);
  });

  it.skipIf(process.platform === 'win32')(
    'names the linter the config chooses in the versions of the lint checks',
    () => {
      const analyzers = [analyzer('eslint-lint'), analyzer('structure')];
      const policy = {
        tools: { eslint: { typedLinter: 'tsrs' }, typescript: { compiler: 'tsgo' } },
      };

      expect(versionsOf(analyzers, policy)).toEqual([
        `eslint-lint@1;lint=tsrs@${TSRS_VERSION}`,
        'structure@1',
      ]);
      expect(versionsOf(analyzers, policy, { TSRS_BINARY: path.join(root, 'missing') })).toEqual([
        'eslint-lint@1;lint=tsgolint',
        'structure@1',
      ]);
      expect(versionsOf([analyzer('eslint-lint')], {})).toEqual([
        `eslint-lint@1;lint=tsrs@${TSRS_VERSION};tsrs@${TSRS_VERSION}`,
      ]);
      expect(versionsOf([analyzer('eslint-lint')], tsgo)).toEqual(['eslint-lint@1']);
    },
  );

  it('leaves tsgo runs, test runs and other languages alone', () => {
    const analyzers = [
      analyzer('structure'),
      analyzer('coverage'),
      analyzer('prettier-format'),
      analyzer('pmd', { packaged: false }),
      analyzer('eslint-lint', { versioned: false }),
    ];
    expect(versionsOf(analyzers, tsgo)).toEqual([
      'structure@1',
      'coverage@1',
      'prettier-format@1',
      'pmd@1',
      undefined,
    ]);
    expect(versionsOf(analyzers, tsrs)).toEqual([
      `structure@1;tsrs@${TSRS_VERSION}`,
      'coverage@1',
      'prettier-format@1',
      'pmd@1',
      undefined,
    ]);
  });

  it('reserves more for tsgo than for tsrs, and still counts what the typed server holds', () => {
    const served = { NITPICKER_TYPED_SERVER: '/tmp/nitpicker-ts-x/s' };
    function programOf(policy: unknown, environment: Readonly<Record<string, string>>): number {
      const sized = withSizeScales(analyzer('structure'), environment);
      const [configured] = applyCompilerVersion([sized], policy, environment);
      return Number(fieldOf(configured?.memoryScale, 'programMegabytes'));
    }
    expect(programOf(tsgo, {})).toBeGreaterThan(programOf(tsrs, {}));
    expect(programOf(tsgo, served)).toBeLessThan(programOf(tsgo, {}));
  });
});
