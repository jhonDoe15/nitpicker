import { describe, expect, it } from 'vitest';
import { folderImports, moduleImportsSection } from './module-imports.mts';

const IMPORTS = [
  { from: 'src/billing/invoice.ts', to: 'src/invoicing/ledger.ts' },
  { from: 'src/billing/invoice.ts', to: 'src/invoicing/totals.ts' },
  { from: 'src/billing/refund.ts', to: 'src/invoicing/ledger.ts' },
  { from: 'src/billing/refund.ts', to: 'src/billing/invoice.ts' },
  { from: 'main.ts', to: 'src/billing/invoice.ts' },
  { from: 'src/invoicing/ledger.ts', to: 'src/billing/invoice.ts' },
];

describe('folder imports', () => {
  it('keeps one edge per importing file and imported folder, without same-folder or root files', () => {
    expect(folderImports(IMPORTS)).toEqual([
      { from: 'src/billing/invoice.ts', to: 'src/invoicing' },
      { from: 'src/billing/refund.ts', to: 'src/invoicing' },
      { from: 'src/invoicing/ledger.ts', to: 'src/billing' },
    ]);
  });
  it('keeps package-name imports that do not lead to source files as package reach', () => {
    expect(
      folderImports([
        { from: 'packages/billing/src/invoice.ts', package: 'packages/tax' },
        { from: 'packages/billing/src/refund.ts', package: 'packages/tax' },
        { from: 'packages/billing/src/invoice.ts', package: 'packages/tax' },
        { from: 'main.ts', package: 'packages/tax' },
      ]),
    ).toEqual([
      { from: 'packages/billing/src/invoice.ts', package: 'packages/tax' },
      { from: 'packages/billing/src/refund.ts', package: 'packages/tax' },
    ]);
  });
  it('publishes the section only when co-change history is enabled', () => {
    expect(moduleImportsSection(IMPORTS, { coChange: true })).toEqual({
      moduleImports: folderImports(IMPORTS),
    });
    expect(moduleImportsSection(IMPORTS, {})).toEqual({});
    expect(moduleImportsSection(IMPORTS, undefined)).toEqual({});
    expect(moduleImportsSection(undefined, { coChange: true })).toEqual({});
  });
});

describe('imports with no target', () => {
  it('drops them, and folds a section of malformed imports to nothing', () => {
    expect(folderImports([{ from: 'src/a/x.ts' }])).toEqual([]);
    expect(moduleImportsSection([7], { coChange: true })).toEqual({ moduleImports: [] });
  });
});
