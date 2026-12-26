import { expect, it } from 'vitest';
import { probed } from '../../test-support/probes/probe.mts';
import { stringValue } from './constant-resolution.mts';

it.each([
  ["'a'", 'a'],
  ['`a`', 'a'],
  ['`a${b}`', undefined],
  ['1', undefined],
  ['name', undefined],
])('reads the text of %s', (expression, text) => {
  expect(probed(`f(${expression});`, 'CallExpression > .arguments', stringValue)).toEqual([text]);
});

it('reads no text from an argument that is not there', () => {
  expect(stringValue(undefined)).toBeUndefined();
});

it('reads no text from a tagged template with an escape JavaScript does not know', () => {
  expect(probed('f`\\u`;', 'TemplateLiteral', stringValue)).toEqual([undefined]);
});
