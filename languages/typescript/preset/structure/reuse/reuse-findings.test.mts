import { mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { findingsOf, reactFiles, rows, usesValues } from '../test-support/reuse-project.mts';

describe('reuse findings', () => {
  it('parses JSX in .tsx and .jsx files', () => {
    const copy = (name: string) =>
      `export const LIMIT = 5;\nexport const ${name} = () => <div className="x">{LIMIT}</div>;\n`;
    const files = reactFiles({ 'src/a.tsx': copy('A'), 'src/b.jsx': copy('B') });

    expect(rows(findingsOf(files))).toEqual([
      ['duplicate-definition', 'src/a.tsx', 'duplicate:LIMIT'],
      ['duplicate-definition', 'src/b.jsx', 'duplicate:LIMIT'],
    ]);
  });

  it('runs for the JavaScript preset on .js and .jsx files', () => {
    const copy = `export const LIMIT = 5;\nexport function get(a) {\n  return a;\n}\n${usesValues('LIMIT', 'get')}`;
    const files = reactFiles(
      {
        'src/a.js': copy,
        'src/b.mjs': copy,
        'src/c.jsx': copy,
        'src/d.js': "import { get } from './a.js';\nimport { get as other } from './e.js';\n",
        'src/e.js': 'export function get(a, b) {\n  return b;\n}\n',
        'src/arrow.svg': '<svg viewBox="0 0 24 24"></svg>\n',
      },
      { 'lucide-react': '1.0.0' },
    );

    expect(rows(findingsOf(files, { preset: 'javascript' }))).toEqual([
      ['duplicate-definition', 'src/a.js', 'duplicate:get'],
      ['duplicate-definition', 'src/a.js', 'duplicate:LIMIT'],
      ['exported-name-collision', 'src/a.js', 'collision:get'],
      ['new-icon-asset', 'src/arrow.svg', 'new-icon-asset'],
      ['duplicate-definition', 'src/b.mjs', 'duplicate:get'],
      ['duplicate-definition', 'src/b.mjs', 'duplicate:LIMIT'],
      ['duplicate-definition', 'src/c.jsx', 'duplicate:get'],
      ['duplicate-definition', 'src/c.jsx', 'duplicate:LIMIT'],
      ['exported-name-collision', 'src/e.js', 'collision:get'],
    ]);
  });

  it('reports nothing for a project without source files', () => {
    expect(findingsOf({ 'README.md': 'x' })).toEqual([]);
  });

  it('keeps one finding per rule, path and identity', () => {
    const copy = `export function f(): void;\nexport function f(a?: number) { return a; }\n${usesValues('f')}`;

    expect(rows(findingsOf({ 'src/a.ts': copy, 'src/b.ts': copy }))).toEqual([
      ['duplicate-definition', 'src/a.ts', 'duplicate:f'],
      ['duplicate-definition', 'src/b.ts', 'duplicate:f'],
    ]);
  });

  it("reports a feature using another feature's persistence, also through its index", () => {
    const features = 'src/main/features';
    const files = {
      [`${features}/billing/invoice.entity.ts`]:
        "import { Entity, Column } from 'typeorm';\n@Entity()\nexport class Invoice {\n  @Column() total = 0;\n}\n",
      [`${features}/billing/invoice.repository.ts`]:
        "import { DataSource } from 'typeorm';\nexport function invoices(source: DataSource) {\n  return source;\n}\n",
      [`${features}/billing/billing.service.ts`]:
        "import { invoices } from './invoice.repository';\nexport function bill() {\n  return invoices;\n}\n",
      [`${features}/billing/index.ts`]:
        "export { invoices } from './invoice.repository';\nexport { bill } from './billing.service';\n",
      [`${features}/orders/cart.ts`]:
        "import { Invoice } from '../billing/invoice.entity';\nimport { invoices } from '../billing';\nexport const cart = [Invoice, invoices];\n",
      [`${features}/orders/totals.ts`]:
        "import { bill } from '../billing';\nexport const totals = bill;\n",
    };

    expect(
      rows(findingsOf(files)).filter(([rule]) => rule === 'foreign-feature-persistence'),
    ).toEqual([
      [
        'foreign-feature-persistence',
        `${features}/orders/cart.ts`,
        `foreign-persistence:${features}/billing/invoice.entity.ts`,
      ],
      [
        'foreign-feature-persistence',
        `${features}/orders/cart.ts`,
        `foreign-persistence:${features}/billing/invoice.repository.ts`,
      ],
    ]);
  });

  it('compares copies that import a file outside the project, or a package by name', () => {
    const outside = mkdtempSync(path.join(tmpdir(), 'nitpicker-outside-'));
    try {
      writeFileSync(path.join(outside, 'tool.ts'), 'export const tool = 1;\n');
      const copy = `import { tool } from '${path.join(outside, 'tool')}';\nimport { map } from 'lodash';\nexport function use(a: number) {\n  return map([a, tool], Number);\n}\n${usesValues('use')}`;

      expect(rows(findingsOf({ 'src/a.ts': copy, 'src/b.ts': copy }))).toEqual([
        ['duplicate-definition', 'src/a.ts', 'duplicate:use'],
        ['duplicate-definition', 'src/b.ts', 'duplicate:use'],
      ]);
    } finally {
      rmSync(outside, { recursive: true, force: true });
    }
  });
});
