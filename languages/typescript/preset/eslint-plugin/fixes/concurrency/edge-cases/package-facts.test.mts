import { mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterAll, describe, expect, it } from 'vitest';
import { probed } from '../../test-support/probe-calls.mts';
import { importingDependency } from '../facts/package-facts.mts';

const roots: string[] = [];
afterAll(() => {
  for (const root of roots) {
    rmSync(root, { recursive: true, force: true });
  }
});

function importFor(manifest: object, file: string): string | undefined {
  const root = mkdtempSync(path.join(tmpdir(), 'nitpicker-package-facts-'));
  roots.push(root);
  writeFileSync(path.join(root, 'package.json'), JSON.stringify(manifest));
  const source = { code: 'run();', selector: 'CallExpression', filename: path.join(root, file) };
  const found = probed(source, (context, node) =>
    importingDependency(context, node, { module: 'p-map', local: 'pMap', esmOnlyFrom: 5 }),
  );
  return found[0]?.local;
}

const esm = { type: 'module', dependencies: { 'p-map': '^7.0.0' } };

describe('importing an ES module only dependency', () => {
  it('imports it into a module file', () => {
    expect(importFor(esm, 'a.ts')).toBe('pMap');
  });

  it.each([
    ['a CommonJS file of a module package', esm, 'a.cts'],
    ['a dependency without a version range', { dependencies: { 'p-map': 7 } }, 'a.ts'],
  ])('does not import it into %s', (_name, manifest, file) => {
    expect(importFor(manifest, file)).toBeUndefined();
  });
});
