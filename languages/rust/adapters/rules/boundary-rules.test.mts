import { describe, expect, it } from 'vitest';
import { rustBoundaryFindings } from './boundary-rules.mts';
import type { RustSource } from '../rust-types.mts';

const SHARED = 'src/shared.rs';
const BILLING = 'src/features/billing.rs';
const INVOICE = 'src/features/billing/invoice.rs';
const STORE = 'src/features/billing/db/store.rs';
const ORDERS = 'src/features/orders/mod.rs';

function source(path: string): RustSource {
  return { path, text: '', test: false, testLines: [] };
}

const SOURCES = [SHARED, BILLING, INVOICE, STORE, ORDERS].map(source);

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

  it('counts neither a single file in a features folder nor a crate source folder', () => {
    const helper = 'src/features/error.rs';
    const flags = 'crates/features/src/parse/flags.rs';
    const sources = [...SOURCES, source(helper), source(flags)];
    const imports = [edge(helper, BILLING), edge(BILLING, helper), edge(ORDERS, flags)];
    expect(rustBoundaryFindings({ imports }, sources, {})).toEqual([]);
  });

  it('leaves generated files out', () => {
    const marked = SOURCES.map((source) =>
      source.path === SHARED ? { ...source, text: '// @generated\n' } : source,
    );
    expect(rustBoundaryFindings({ imports: [edge(SHARED, ORDERS)] }, marked, {})).toEqual([]);

    const pbjson = 'src/generated/pbjson.rs';
    expect(
      rustBoundaryFindings({ imports: [edge(pbjson, ORDERS)] }, [...SOURCES, source(pbjson)], {}),
    ).toEqual([]);
  });

  it('follows the configured feature roots', () => {
    const imports = [edge(SHARED, ORDERS)];
    expect(found(imports, { layout: { featureRoots: [] } })).toEqual([]);
  });
});
