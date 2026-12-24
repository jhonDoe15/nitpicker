import { describe, expect, it } from 'vitest';
import { scanKotlinSource } from '../typed/typed-scan.mts';
import { httpSources as untypedHttpSources } from './http-sources.mts';

type Source = { from: number; to: number; header: string | undefined };

const httpSources: (scanned: ReturnType<typeof scanKotlinSource>) => Source[] = untypedHttpSources;

function found(source: string): (string | undefined)[][] {
  return httpSources(scanKotlinSource(source)).map(({ from, to, header }) => [
    source.slice(from, to),
    header,
  ]);
}

const READ = 'request.getHeader("Accept")';

const NAME = 'accept';

describe('httpSources', () => {
  it.each([
    ['a local on the last line of a file', `val accept = ${READ}`, [[READ, NAME]]],
    [
      'a top-level local and its later use',
      `val accept = ${READ}\nval json = accept`,
      [
        [READ, NAME],
        [NAME, NAME],
      ],
    ],
    [
      'an abstract method, which has no body to use the header in',
      'interface Api {\n    fun get(@RequestHeader("Accept") accept: String)\n}\n',
      [],
    ],
    [
      'a constructor parameter',
      'class Api(@RequestHeader("Accept") val accept: String) {\n    val json = accept\n}\n',
      [[NAME, NAME]],
    ],
  ])('reads %s', (_name, source, expected) => {
    expect(found(source)).toEqual(expected);
  });
});
