import { expect, it } from 'vitest';

it('anchors every alternative', () => {
  expect(output).toMatch(/^a|b$/u);
  expect(output).toMatch(/^a$|b/u);
  expect(output).toMatch(/a|^b$/u);
  expect(output).toMatch(/^a|[|]b$/u);
  expect(output).toMatch(/^a\$/u);
  expect(output).toMatch(/^a$|^b$/u);
  expect(output).toMatch(/^(?:a|b)$/u);
  expect(output).toMatch(/^[|]$/u);
  expect(output).toMatch(/^a\|b$/u);
  expect(output).toMatch(/^C:\\$/u);
  expect(output).toMatch(/^[[a-z]\q{ch|sh}]$/v);
  expect(output).toMatch(/^[(]|b$/u);
  expect(output).toMatch(/^ok$/m);
});
