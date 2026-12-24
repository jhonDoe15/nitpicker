import { afterAll } from 'vitest';
import { typedIoProject } from '../../../test-support/projects/typed-io-project.mts';
import { typescriptRuleTester } from '../../../test-support/rule-tester.mts';
import { typedCases } from '../../../test-support/typed-cases.mts';
import { rule as lookupRule } from './no-lookup-per-element.mts';
import { rule as fanOutRule } from './unbounded-reactive-fan-out.mts';

const RX = 'import { from, mergeMap, mergeAll, merge, concatMap, take, map } from "rxjs";\n';
const FETCH = 'mergeMap((id) => from(fetch(id)))';

const BOUNDED = 'mergeMap((id) => from(fetch(id)), 8)';

function bounded(code: string) {
  const suggestions = [{ messageId: 'limit', output: code.replace(FETCH, BOUNDED) }];
  return [{ messageId: 'operator', suggestions }];
}

const fanOut = (body: string) => ({ code: `${RX}${body}`, errors: bounded(`${RX}${body}`) });

typescriptRuleTester().run('unbounded-reactive-fan-out call shapes', fanOutRule, {
  valid: [
    `import rx from "rxjs"; rx.from(ids).pipe(rx.mergeMap((id) => fetch(id)));`,
    `import * as rx from "rxjs"; rx(ids); makeOperator()();`,
    `${RX}from(...[]).pipe(${FETCH});`,
    `${RX}from().pipe(${FETCH});`,
    `${RX}from(load[kind]()).pipe(${FETCH});`,
    `${RX}from([first, second]).pipe(${FETCH});`,
    `${RX}from(ids).pipe(take(10), ${FETCH});`,
    `${RX}from(ids).pipe(take(sizes[i + 1]), ${FETCH});`,
    `${RX}merge(...ids.map((id) => from(fetch(id))), 4);`,
    `${RX}const all = mergeAll(); ids.map((id) => from(fetch(id))).forEach(all);`,
  ].map((code) => ({ code })),
  invalid: [
    fanOut(`from([...ids]).pipe(${FETCH});`),
    fanOut(`from(ids).pipe(map((id) => id)).pipe(${FETCH});`),
    fanOut(`from(this.ids).pipe(${FETCH});`),
    fanOut(`from(ids).pipe(operators[0 + 1](), ${FETCH});`),
    fanOut(`from(ids).pipe(custom(), ${FETCH});`),
    {
      code: `${RX}import { asyncScheduler } from "rxjs"; merge(...ids.map((id) => from(fetch(id))), asyncScheduler);`,
      errors: [{ messageId: 'merge' }],
    },
  ],
});

const typedSources = typedCases('nitpicker-reactive-sources-', { lib: ['ES2022', 'DOM'] });
afterAll(typedSources.cleanup);

const from = (type: string) => `${RX}export function f(ids: ${type}) { from(ids).pipe(${FETCH}); }`;

typedSources.tester.run('unbounded-reactive-fan-out typed sources', fanOutRule, {
  valid: [
    from('string'),
    from('number'),
    from('Promise<string>'),
    `${RX}export function f(ids: string[], limit: any) { merge(...ids.map((id) => from(fetch(id))), limit); }`,
  ].map((code) => typedSources.typed(code)),
  invalid: [from('any'), from('string[] | Set<string>'), from('unknown')].map((code) =>
    typedSources.typed(code, bounded(code)),
  ),
});

const STORE = [
  "import { Repository } from 'typeorm';",
  'export class Owner { id = ""; }',
  'export declare const owners: Repository<Owner>;',
].join('\n');

const { tester, typed } = typedIoProject('reactive-lookup-shapes', STORE);

const lookup = (body: string) =>
  typed(`${RX}import { owners } from "./store";\ndeclare const ids: string[];\n${body}`);

tester.run('no-lookup-per-element call shapes', lookupRule, {
  valid: [
    lookup('from(ids).pipe(mergeMap("id"));'),
    lookup('from(ids).pipe(mergeMap(owners.findOneBy));'),
    lookup(
      'const a = (id: string) => b(id); const b = (id: string) => c(id); const c = (id: string) => d(id); ' +
        'const d = (id: string) => id; from(ids).pipe(concatMap((id) => a(id)));',
    ),
  ],
  invalid: [
    {
      ...lookup(
        'declare const service: { accounts: { filtered: { byRegion: { andByTheOwnerOfTheAccount: { ids: string[] } } } } };\n' +
          'from(service.accounts.filtered.byRegion.andByTheOwnerOfTheAccount.ids).pipe(concatMap((id) => owners.findOneBy({ id })));',
      ),
      errors: [
        {
          messageId: 'lookup',
          data: {
            operator: 'concatMap',
            callee: '`owners.findOneBy()`',
            collection: 'the collection',
          },
        },
      ],
    },
  ],
});
