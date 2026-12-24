import { describe, expect, it } from 'vitest';
import { scanKotlinSource } from '../typed/typed-scan.mts';
import { argumentName, argumentText, declarationOf, functionAround } from './query-scope.mts';

const SOURCE = `val base = "select 1"
fun load(limit: Int) {
    run()
    run("a" + limit)
    run(load(limit))
    run(missing)
    run(limit)
    run(base)
}
val last = base`;

const scanned = scanKotlinSource(SOURCE);
const opens = [...SOURCE.matchAll(/run\(/g)].map((match) => match.index + 'run'.length);

describe('the arguments a query call takes', () => {
  it('gives a text only for a literal or a name that holds one', () => {
    expect(opens.map((open) => argumentText(scanned, open, undefined))).toEqual([
      undefined,
      undefined,
      undefined,
      undefined,
      undefined,
      'select 1',
    ]);
  });

  it('gives a name only for a plain name', () => {
    expect(opens.map((open) => argumentName(scanned, open))).toEqual([
      undefined,
      undefined,
      undefined,
      'missing',
      'limit',
      'base',
    ]);
  });

  it('reads a declaration to the end of its line or of the source', () => {
    expect([
      declarationOf(scanned, 'base', undefined),
      declarationOf(scanned, 'last', undefined),
      declarationOf(scanned, 'missing', undefined),
    ]).toEqual([' "        "', ' base', undefined]);
  });

  it('takes everything before the first function as its own scope', () => {
    const { start, end } = functionAround(SOURCE, 0);

    expect([start, end]).toEqual([0, SOURCE.indexOf('fun load')]);
  });
});
