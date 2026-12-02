import { typescriptRuleTester } from '../../../test-support/rule-tester.mts';
import { rule } from './unbounded-reactive-fan-out.mts';

const RX = 'import { from, mergeMap } from "rxjs";\n';
const FETCH = 'mergeMap((id) => from(fetch(id)))';
const BOUNDED = 'mergeMap((id) => from(fetch(id)), 8)';
const NO_ES_GLOBALS = { globals: { Infinity: 'off', undefined: 'off' } } as const;

function unbounded(collection: string, output: string) {
  return [
    {
      messageId: 'operator' as const,
      data: {
        via: '',
        target: 'remote service',
        operator: 'mergeMap',
        operation: 'fetch()',
        collection,
      },
      suggestions: [{ messageId: 'limit' as const, data: { limit: '8' }, output }],
    },
  ];
}

typescriptRuleTester().run('unbounded-reactive-fan-out sources', rule, {
  valid: [],
  invalid: [
    {
      code: `${RX}from(batch.ids).pipe(${FETCH});`,
      errors: unbounded('batch.ids', `${RX}from(batch.ids).pipe(${BOUNDED});`),
    },
    ...['Infinity', 'undefined'].map((limit) => ({
      code: `${RX}from(ids).pipe(mergeMap((id) => from(fetch(id)), ${limit}));`,
      errors: unbounded('ids', `${RX}from(ids).pipe(${BOUNDED});`),
      languageOptions: NO_ES_GLOBALS,
    })),
  ],
});
