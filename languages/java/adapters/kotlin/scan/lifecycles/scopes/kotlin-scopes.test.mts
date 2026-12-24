import { describe, expect, it } from 'vitest';
import { classBodies, memberFunctions, memberProperties } from './kotlin-scopes.mts';

const SOURCE = `class Totals(private val step: Int = 1) {
    abstract fun skip()
    fun total() = sum(
        step,
        step,
    )
    fun run() { total() }
    val last = 2 }`;

const [body] = classBodies(SOURCE);
const held = body ?? { name: '', open: 0, end: 0, offset: 0 };

describe('the members of a class', () => {
  it('opens the body past a default value in the constructor', () => {
    expect({ name: held.name, open: held.open }).toEqual({
      name: 'Totals',
      open: SOURCE.indexOf('{'),
    });
  });

  it('spans an expression body over its lines and leaves out an abstract function', () => {
    expect(
      memberFunctions(SOURCE, held).map(({ name, open, end }) => [name, SOURCE.slice(open, end)]),
    ).toEqual([
      ['total', '= sum(\n        step,\n        step,\n    )'],
      ['run', '{ total() '],
    ]);
  });

  it('reads a property on the last line to the end of the source', () => {
    expect(memberProperties(SOURCE, held).map(({ name, text }) => [name, text])).toEqual([
      ['last', 'val last = 2 }'],
    ]);
  });
});
