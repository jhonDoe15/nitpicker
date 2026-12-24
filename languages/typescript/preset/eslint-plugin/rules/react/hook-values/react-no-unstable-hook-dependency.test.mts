import { createReactRuleTester, filename } from '../test-support/tester.mts';
import { rule } from './react-no-unstable-hook-dependency.mts';

const tester = createReactRuleTester();

function inPanel(hooks: string, body: string) {
  return `import { useEffect, useLayoutEffect, useMemo, useCallback, useState, useRef } from 'react';
${hooks}
export function Panel() {
  const [rows, setRows] = useState([]);
  const previous = useRef(null);
  ${body}
  return <div />;
}`;
}

const FRESH = 'function useFilters() { const status = useStatus(); return { status }; }';
const ACTS = 'const filters = useFilters(); useEffect(() => { fetch(filters); }, [filters]);';

function valid(hooks: string, body = ACTS) {
  return { filename, code: inPanel(hooks, body) };
}

function invalid(
  hooks: string,
  body = ACTS,
  { kind = 'object', name = 'filters', action = 'fetch' } = {},
) {
  const stabiliser = kind === 'function' ? 'useCallback' : 'useMemo';
  const data = { hook: 'useFilters', kind, name, action, stabiliser };
  return {
    filename,
    code: inPanel(hooks, body),
    errors: [{ messageId: 'unstableDependency' as const, data }],
  };
}

tester.run('react-no-unstable-hook-dependency', rule, {
  valid: [
    valid('function useFilters() { const s = useStatus(); return useMemo(() => ({ s }), [s]); }'),
    valid('function useFilters() { const [value] = useState({}); return value; }'),
    valid('const EMPTY = []; function useFilters() { return EMPTY; }'),
    valid('function useFilters(cache) { return cache.get(1); }'),
    valid('function useFilters() { if (useFlag()) return {}; return useStored(); }'),
    valid('function useFilters() { if (useFlag()) return {}; }'),
    valid('async function useFilters() { return {}; }'),
    valid("import { useFilters } from 'some-library';"),
    valid(FRESH, 'const filters = useFilters(); useEffect(() => { log(filters); }, [filters]);'),
    valid(FRESH, 'const filters = useFilters(); useMemo(() => fetch(filters), [filters]);'),
    valid(FRESH, 'const { status } = useFilters(); useEffect(() => { fetch(status); }, [status]);'),
    valid(FRESH, 'const f = useFilters(); useEffect(() => { fetch(f); }, [f.status]);'),
    valid(
      FRESH,
      `const filters = useFilters();
       useEffect(() => { if (rows.length) return; setRows(load(filters)); }, [filters, rows]);`,
    ),
    valid(
      FRESH,
      `const filters = useFilters();
       useEffect(() => {
         const done = previous.current === filters.status;
         if (done) return;
         previous.current = filters.status;
         fetch(filters);
       }, [filters]);`,
    ),
  ],
  invalid: [
    invalid(FRESH),
    invalid('const useFilters = () => ({ a: 1 });'),
    invalid('function useFilters() { const found = {}; found.a = 1; return found; }'),
    invalid('function read() { return {}; } function useFilters() { return read(); }'),
    invalid('function useFilters() { return [1, 2]; }', ACTS, { kind: 'array' }),
    invalid(
      'function useFilters() { const load = () => 1; return { load }; }',
      'const { load } = useFilters(); useEffect(() => { setRows(load()); }, [load]);',
      { kind: 'function', name: 'load', action: 'setRows' },
    ),
    invalid(
      'function useFilters() { return [1, () => 2]; }',
      'const [, save] = useFilters(); useLayoutEffect(() => { fetch(save); }, [save]);',
      { kind: 'function', name: 'save' },
    ),
    invalid(
      FRESH,
      `const filters = useFilters();
       useEffect(() => { if (filters.status) history.replaceState(null, ''); }, [filters]);`,
      { action: 'replaceState' },
    ),
  ],
});
