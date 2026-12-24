import { runCases } from '../loop-assertions/test-support/rule-cases.mts';

function looped(head: string): [string, string, string] {
  return [`test('x', () => { for (${head}) { expect(run()).toBe(1); break; } });`, 'loop', 'for'];
}

runCases('no-assertion-in-loop for statements that may never start', {
  valid: ["test('x', () => { for (let i = 0; i < 3; i++) { expect(run(i)).toBe(1); } });"],
  invalid: [
    looped('let i = 0; i < count; i++'),
    looped('let i = start; i < 3; i++'),
    looped(';;'),
    looped('let i = 0; j < 3; i++'),
    looped('let i = 0; i === 0; i++'),
    looped('let i = 0; ready(); i++'),
    looped('i = 0; i < 3; i++'),
    looped('let i = 3; i < 3; i++'),
  ],
});

runCases('no-assertion-in-loop inline and nested assertions', {
  valid: [],
  invalid: [
    [
      "test('x', () => { for (const a of list) { (() => { expect(a).toBe(1); })(); } });",
      'loop',
      'for...of',
    ],
    [
      "test('x', () => { for (const a of list) { if (a) { expect(a).toBe(1); } expect(a).toBe(2); } });",
      'loop',
      'for...of',
    ],
  ],
});

runCases('no-assertion-in-loop over a table written with a type wrapper', {
  valid: [],
  invalid: [
    [
      "const rows = [1, 2] as const; test('x', () => { for (const r of rows) { expect(r).toBe(1); } });",
      'table',
      'for...of',
    ],
  ],
});
