import type { RuleEntry, RuleKeys } from '../typed/rule-types.mts';

export const PROJECT_CHECK_RULE_IDS = {
  listItemFetch: 'list-item-fetch',
  undefinedClientEnv: 'undefined-client-env',
  stalePropCopy: 'stale-prop-copy',
  lossyJsonType: 'lossy-json-type',
};

const STRUCTURE = 'structure';
const SCRIPTS = {
  typescript: true,
  javascript: true,
  java: false,
  kotlin: false,
  python: false,
  go: false,
  rust: false,
};

export function projectCheckRules(ids: RuleKeys<typeof PROJECT_CHECK_RULE_IDS>): RuleEntry[] {
  return [
    {
      id: ids.listItemFetch,
      check: STRUCTURE,
      limit:
        'report-only: a list over runtime data whose rendered component, or one below it, asks a TanStack Query or SWR hook for data keyed by the entry, so the list sends a request for each entry; literal lists, lists cut to five or fewer, shared keys, queries that wait for the reader, filled caches, batching and other services are left alone',
      enforcedBy: SCRIPTS,
      reportOnly: true,
    },
    {
      id: ids.undefinedClientEnv,
      check: STRUCTURE,
      limit:
        "report-only: code that runs in the browser (a client module, a page of the pages router or a module that one of them imports, or any module of a Vite app) and reads an environment variable that is undefined there: in Next.js a name without the `NEXT_PUBLIC_` prefix, or a public name read any other way than spelled out as `process.env.NEXT_PUBLIC_NAME`; in a Vite app an `import.meta.env` name without the `VITE_` prefix; code that only the server runs, names the bundler's configuration sets, and shared code with another value for a missing one are left alone",
      enforcedBy: SCRIPTS,
      reportOnly: true,
    },
    {
      id: ids.stalePropCopy,
      check: STRUCTURE,
      limit:
        'report-only: a component that copies a prop into `useState` and never sets it from the prop again, rendered without a `key` where its parent can put another value from its own state in that prop while the component stays on screen; props named as a starting value, state about how it looks, dialogs that close before another value is picked, and lists are left alone',
      enforcedBy: SCRIPTS,
      reportOnly: true,
    },
    {
      id: ids.lossyJsonType,
      check: STRUCTURE,
      limit:
        'report-only: a value read with `.json()` or `JSON.parse` is given a type in which a member is a `Date`, `Map` or `Set`, which JSON cannot hold; members the same function converts, a reviver, functions that say they revive, and libraries that bring the values back are left alone',
      enforcedBy: { ...SCRIPTS, javascript: false },
      reportOnly: true,
    },
  ];
}
