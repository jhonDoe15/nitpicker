import { expect, it } from 'vitest';
import { probed } from '../../../test-support/probes/probe.mts';
import { isEstreeConsumed } from './consumed.mts';

it.each([
  ['async () => { await read(); }', true],
  ['() => { return read(); }', true],
  ['function* f() { yield read(); }', true],
  ['() => read()', true],
  ['() => { const rows = read()!; }', false],
  ['async () => { await (read() as Rows); }', true],
  ['read().then(use)', true],
  ["read()['then'](use)", false],
  ['read().stream()', false],
  ['queue[read()]', false],
  ['jobs.push(read())', true],
  ['jobs.push([read()])', true],
  ['Promise.all([read()])', true],
  ['Bluebird.all([read()])', false],
  ['Promise.resolve(read())', false],
  ['use(read())', false],
  ['const [rows] = [read()]', false],
  ['read()', false],
])('judges whether %s uses the result of the call', (code, consumed) => {
  expect(probed(`${code};`, 'CallExpression[callee.name="read"]', isEstreeConsumed)).toEqual([
    consumed,
  ]);
});
