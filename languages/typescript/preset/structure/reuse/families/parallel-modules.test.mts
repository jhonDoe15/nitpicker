import { describe, expect, it } from 'vitest';
import { familyFixture as fixture } from '../../test-support/family-fixtures.mts';
import { ruleFindings } from '../../test-support/reuse-project.mts';

const parallel = ruleFindings('parallel-modules');

describe('parallel-modules', () => {
  it('reports each module of a family that repeats the same parts in another order', () => {
    const findings = parallel(fixture('parallel'));

    expect(findings.map(({ path: file, location }) => [file, location])).toEqual([
      ['src/go/go-analyzer.ts', { line: 1 }],
      ['src/python/python-analyzer.ts', { line: 1 }],
      ['src/rust/rust-analyzer.ts', { line: 1 }],
    ]);
    expect(findings[0]?.message.split(' If this is intended')[0]).toBe(
      [
        'This module repeats 7 parts of src/python/python-analyzer.ts, src/rust/rust-analyzer.ts',
        '(`GoAnalyzer`, `ANALYZER_TIMEOUT_MS`, `MUTATION_SHARD_WEIGHT` and 4 more),',
        'with renamed names or reordered statements.',
        'Move the shared parts into one module that takes the parts that differ as parameters.',
      ].join(' '),
    );
    expect(findings.map(({ classification }) => classification)).toEqual([
      'descriptive',
      'descriptive',
      'descriptive',
    ]);
    expect(new Set(findings.map(({ identity }) => identity)).size).toBe(1);
  });

  it('leaves out two copies and a third module whose parts only share names', () => {
    expect(parallel(fixture('parallel-clean'))).toEqual([]);
  });
});

function analyzer(folder: string, name: string, statements: string): string {
  return [
    `export type ${name}Settings = { readonly root: string; readonly depth: number };`,
    `const LIMIT = 40;`,
    `export function ${folder}Files(root: string, names: readonly string[]): string[] {`,
    `  const kept = names.filter((entry) => entry.startsWith('${folder}') && entry.length < LIMIT);`,
    `  return kept.map((entry) => \`\${root}/\${entry}\`);`,
    `}`,
    `export function measure${name}(values: readonly number[]): number {`,
    statements,
    `}`,
    `export default function main(): number { return LIMIT + LIMIT + LIMIT + LIMIT + LIMIT + LIMIT; }`,
    `export function tiny(): number { return 1; }`,
  ].join('\n');
}

const SUM = [
  '  const positive = values.filter((value) => value > 0);',
  '  const total = positive.reduce((sum, value) => sum + value, 0);',
  '  return total / Math.max(positive.length, 1);',
].join('\n');

describe('parallel-modules limits', () => {
  it('matches renamed parts and string literals that name the module folder', () => {
    const files = {
      'src/alpha/alpha.ts': analyzer('alpha', 'Alpha', SUM),
      'src/beta/beta.ts': analyzer('beta', 'Beta', SUM),
      'src/gamma/gamma.ts': analyzer('gamma', 'Gamma', SUM),
    };

    expect(parallel(files).map(({ path: file }) => file)).toEqual(Object.keys(files));
  });

  it('leaves out copies in one folder and parts that are too small to count', () => {
    const files = {
      'src/alpha/alpha.ts': analyzer('alpha', 'Alpha', SUM),
      'src/alpha/beta.ts': analyzer('beta', 'Beta', SUM),
      'src/gamma/gamma.ts': analyzer('gamma', 'Gamma', '  return values.length;'),
    };

    expect(parallel(files)).toEqual([]);
  });

  it('reports each module once, for the largest family it belongs to', () => {
    const files = Object.fromEntries(
      ['alpha', 'beta', 'gamma', 'delta'].map((folder) => [
        `src/${folder}/${folder}.ts`,
        analyzer(folder, folder.toUpperCase(), SUM),
      ]),
    );
    const findings = parallel(files);

    expect(findings).toHaveLength(4);
    expect(new Set(findings.map(({ identity }) => identity)).size).toBe(1);
  });

  it('leaves out the route settings a framework reads from each module', () => {
    const page = (folder: string) =>
      [
        "export const dynamic = 'force-dynamic';",
        'export const revalidate = 60;',
        "export const runtime = 'nodejs';",
        `export async function generateMetadata(): Promise<{ title: string }> {`,
        `  const title = await Promise.resolve('${folder}');`,
        '  return { title: title.toUpperCase() };',
        '}',
        `export function ${folder}Files(root: string, names: readonly string[]): string[] {`,
        '  const kept = names.filter((entry) => entry.startsWith(root));',
        `  return kept.map((entry) => \`\${root}/\${entry}\`);`,
        '}',
      ].join('\n');
    const files = Object.fromEntries(
      ['alpha', 'beta', 'gamma'].map((folder) => [`src/${folder}/page.ts`, page(folder)]),
    );

    expect(parallel(files)).toEqual([]);
  });

  it('skips a name that more than 64 modules define', () => {
    const files = Object.fromEntries(
      Array.from({ length: 65 }, (_, index) => [
        `src/m${String(index)}/m.ts`,
        analyzer('shared', 'Shared', SUM),
      ]),
    );

    expect(parallel(files)).toEqual([]);
  });
});
