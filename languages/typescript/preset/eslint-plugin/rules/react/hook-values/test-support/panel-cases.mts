import { filename } from '../../test-support/tester.mts';

type Panel = { readonly filename: string; readonly code: string };
type InvalidPanel = Panel & {
  errors: { messageId: 'unstableDependency'; data: Record<string, string> }[];
};

function inPanel(hooks: string, body: string): string {
  return `import { useEffect, useLayoutEffect, useMemo, useCallback, useState, useRef } from 'react';
${hooks}
export function Panel() {
  const [rows, setRows] = useState([]);
  const previous = useRef(null);
  ${body}
  return <div />;
}`;
}

export const FRESH = 'function useFilters() { const status = useStatus(); return { status }; }';
export const ACTS =
  'const filters = useFilters(); useEffect(() => { fetch(filters); }, [filters]);';

export function valid(hooks: string, body = ACTS): Panel {
  return { filename, code: inPanel(hooks, body) };
}

export function invalid(
  hooks: string,
  body = ACTS,
  { kind = 'object', name = 'filters', action = 'fetch' } = {},
): InvalidPanel {
  const stabiliser = kind === 'function' ? 'useCallback' : 'useMemo';
  const data = { hook: 'useFilters', kind, name, action, stabiliser };
  return {
    filename,
    code: inPanel(hooks, body),
    errors: [{ messageId: 'unstableDependency', data }],
  };
}

export const SEEN =
  'const seen = useRef(new Set()); const { open, setOpen, setOther } = useToggle(); const [, setOnly] = useState();';
