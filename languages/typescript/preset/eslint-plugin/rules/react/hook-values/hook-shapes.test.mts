import { createReactRuleTester } from '../test-support/tester.mts';
import { invalid, SEEN, valid } from './test-support/panel-cases.mts';
import { rule } from './react-no-unstable-hook-dependency.mts';

const tester = createReactRuleTester();
const PLAIN = 'function useFilters() { return { a: 1 }; }';
const acting = (body: string) =>
  `const filters = useFilters(); useEffect(() => { ${body} }, [filters]);`;

function linked(length: number): string {
  const links = Array.from(
    { length },
    (_, index) => `const v${String(index + 1)} = v${String(index)};`,
  );
  return `function useFilters() { const v0 = {}; ${links.join(' ')} return v${String(length)}; }`;
}

tester.run('react-no-unstable-hook-dependency what a hook returns', rule, {
  valid: [
    valid('function useFilters() { if (useFlag()) { return; } return {}; }'),
    valid('function useFilters() { return SHARED[0]; }'),
    valid(linked(9)),
    valid(PLAIN, 'const [found] = useFilters(); useEffect(() => { fetch(found); }, [found]);'),
    ...['{ b: 1 }', '{ a: {}, ...rest }', "{ a: {}, ['b']: 1 }", '{ get a() { return {}; } }'].map(
      (returned) =>
        valid(
          `function useFilters(rest) { return ${returned}; }`,
          'const { a } = useFilters(); useEffect(() => { fetch(a); }, [a]);',
        ),
    ),
    valid(
      'function useFilters(rest) { return [...rest, {}]; }',
      'const [, a] = useFilters(); useEffect(() => { fetch(a); }, [a]);',
    ),
    valid(
      'function useFilters() { return [1]; }',
      'const [, a] = useFilters(); useEffect(() => { fetch(a); }, [a]);',
    ),
  ],
  invalid: [
    invalid(linked(2)),
    invalid('function useFilters() { return useFlag() ? { a: 1 } : {}; }'),
    invalid('const useFilters = function () { return {}; };'),
    invalid(
      'function useFilters() { return { load() {} }; }',
      'const { load } = useFilters(); useEffect(() => { fetch(load); }, [load]);',
      { kind: 'function', name: 'load' },
    ),
    invalid(
      'function useFilters() { return { a: [] }; }',
      'const { a } = useFilters(); useEffect(() => { fetch(a); }, [a]);',
      { kind: 'array', name: 'a' },
    ),
  ],
});

tester.run('react-no-unstable-hook-dependency how the value is bound', rule, {
  valid: [
    valid(PLAIN, 'let filters = useFilters(); useEffect(() => { fetch(filters); }, [filters]);'),
    valid(PLAIN, 'useEffect(() => { fetch(missing); }, [missing]);'),
    valid(PLAIN, 'function own() {} useEffect(() => { fetch(own); }, [own]);'),
    valid('const useFilters = other;'),
    valid('', `const useFilters = () => ({}); ${acting('fetch(filters);')}`),
    valid(PLAIN, 'const [...a] = useFilters(); useEffect(() => { fetch(a); }, [a]);'),
    valid(PLAIN, 'const { b: { a } } = useFilters(); useEffect(() => { fetch(a); }, [a]);'),
  ],
  invalid: [],
});

tester.run('react-no-unstable-hook-dependency which effects act', rule, {
  valid: [
    ...[
      'log(filters);',
      'const notify = log; notify(filters);',
      'const notify = load(); notify(filters);',
      'function notify() {} notify(filters);',
      'load()(filters);',
      'handlers[0](filters);',
      'const router = []; router.push(filters);',
      'const router = previous.current; router.push(filters);',
      'rows.push(filters);',
      'previous.current = () => fetch(filters);',
    ].map((body) => valid(PLAIN, acting(body))),
  ],
  invalid: [
    invalid(PLAIN, acting('api.client.subscribe(filters);'), { action: 'subscribe' }),
    invalid(PLAIN, acting('navigator.sendBeacon(filters);'), { action: 'sendBeacon' }),
    invalid(PLAIN, acting('router.push(filters);'), { action: 'push' }),
    invalid(PLAIN, acting('const history = load(); history.replace(filters);'), {
      action: 'replace',
    }),
    invalid(PLAIN, acting('function router() {} router.push(filters);'), { action: 'push' }),
    invalid(PLAIN, acting('rows.map(() => fetch(filters));')),
  ],
});

tester.run('react-no-unstable-hook-dependency effects that stop after one run', rule, {
  valid: [
    ...[
      'if (seen.current.has(filters)) { return; } seen.current.add(filters); fetch(filters);',
      'seen.current || fetch(filters); seen.current = true;',
      'if (!open) { setOpen(true); fetch(filters); }',
    ].map((body) => valid(PLAIN, `${SEEN} ${acting(body)}`)),
  ],
  invalid: [
    ...[
      'if (open) { setOther(true); fetch(filters); }',
      'if (open) { setMissing(true); fetch(filters); }',
      'if (open) { setOwn(true); fetch(filters); } function setOwn() {}',
      'if (open) { setOnly(true); fetch(filters); }',
      'if (open) { seen.last = true; fetch(filters); }',
      'if (open) { rows[0].current = true; fetch(filters); }',
      'if (open) { load().current = true; fetch(filters); }',
      'if (open) { seen.add(filters); fetch(filters); }',
    ].map((body) => {
      const action = body.includes('setOnly') ? 'setOnly' : 'fetch';
      return invalid(PLAIN, `${SEEN} ${acting(body)}`, { action });
    }),
  ],
});
