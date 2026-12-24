import { expect, it } from 'vitest';
import { firstCaptures } from './captures.mts';

it('lists the first group of every match in the order of the text', () => {
  expect(firstCaptures('b=2 a=1 c=', /(\w)=(\d)/gu)).toEqual(['b', 'a']);
  expect(firstCaptures('nothing', /(\w)=/gu)).toEqual([]);
});
