import type { RuleEntry, RuleKeys } from '../typed/rule-types.mts';

export const LIST_FETCH_RULE_IDS = {
  listItemFetch: 'list-item-fetch',
};

export function listFetchRules(ids: RuleKeys<typeof LIST_FETCH_RULE_IDS>): RuleEntry[] {
  return [
    {
      id: ids.listItemFetch,
      check: 'structure',
      limit:
        'report-only: a list over runtime data whose rendered component, or one below it, asks a TanStack Query or SWR hook for data keyed by the entry, so the list sends a request for each entry; literal lists, lists cut to five or fewer, shared keys, queries that wait for the reader, filled caches, batching and other services are left alone',
      enforcedBy: {
        typescript: true,
        javascript: true,
        java: false,
        kotlin: false,
        python: false,
        go: false,
        rust: false,
      },
      reportOnly: true,
    },
  ];
}
