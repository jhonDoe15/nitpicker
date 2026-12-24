import { describe, expect, it } from 'vitest';
import { rustBoundaryFindings } from './boundary-rules.mts';
import type { RustSource } from '../rust-types.mts';

const SHARED = 'src/shared.rs';
const BILLING = 'src/features/billing.rs';
const INVOICE = 'src/features/billing/invoice.rs';
const STORE = 'src/features/billing/db/store.rs';
const ORDERS = 'src/features/orders/mod.rs';

const SOURCES: RustSource[] = [SHARED, BILLING, INVOICE, STORE, ORDERS].map((path) => ({
  path,
  text: '',
  test: false,
  testLines: [],
}));

function edge(from: string, to: string): Record<string, unknown> {
  return { from, to, names: [{ name: 'Row' }], reexport: false };
}

function found(imports: readonly unknown[], policy = {}): string[] {
  return rustBoundaryFindings({ imports }, SOURCES, policy).map(
    ({ rule, path }) => `${rule} ${path}`,
  );
}

describe('rustBoundaryFindings', () => {
  it('lets a feature be used through its root module and the modules under it', () => {
    expect(found([edge(ORDERS, BILLING), edge(ORDERS, INVOICE)])).toEqual([]);
    expect(found([edge(ORDERS, STORE)])).toEqual([`feature-internal-import ${ORDERS}`]);
    expect(found([edge(BILLING, STORE)])).toEqual([]);
  });

  it('reads a module written as one file like its folder form', () => {
    expect(found([edge(SHARED, ORDERS)])).toEqual([`shared-imports-feature ${SHARED}`]);
    expect(found([edge(BILLING, ORDERS), edge(ORDERS, BILLING)])).toEqual([
      `feature-cycle ${BILLING}`,
      `feature-cycle ${ORDERS}`,
    ]);
  });

  it('follows the configured feature roots', () => {
    const imports = [edge(SHARED, ORDERS)];
    expect(found(imports, { layout: { featureRoots: [] } })).toEqual([]);
  });
});
