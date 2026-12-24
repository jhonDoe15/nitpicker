import { describe, expect, it } from 'vitest';
import { run, summary } from '../../test-support/facts.mts';
import { file, fn, importOf, klass, parameter } from '../../test-support/loose-facts.mts';
import { streamedRowsFindings } from './streamed-rows.mts';

type Options = { returnType?: string | null; supers?: string[]; receiver?: string | undefined };

function streamed(after: unknown, options: Options = {}) {
  const { returnType = 'Stream<Row>', supers = ['JpaRepository'] } = options;
  const receiver = 'receiver' in options ? options.receiver : 'rows';
  const facts = file({
    imports: [importOf('org.springframework.data.jpa.repository.JpaRepository')],
    classes: [
      klass('Rows', { kind: 'interface', supers }),
      klass('Exports', { primaryParameters: [parameter('rows', 'Rows', { property: true })] }),
    ],
    functions: [
      fn('streamAllBy', {
        owner: 'Rows',
        hasBody: false,
        ...(returnType === null ? {} : { returnType }),
      }),
      fn('paths', { owner: 'Exports', line: 3 }),
    ],
    scopes: [
      { id: 0, k: 'class', name: 'Exports', qualified: 'Exports' },
      { id: 1, k: 'fun', parent: 0, name: 'paths', line: 3 },
    ],
    invocations: [{ line: 4, scope: 1, name: 'streamAllBy', receiver, arguments: [], after }],
  });
  return summary(run(streamedRowsFindings, [facts]));
}

describe('StreamedRowsCollected', () => {
  it.each([
    ['toList', ['toList']],
    ['map then collect', ['map', 'collect']],
    ['asSequence then groupBy', ['asSequence', 'groupBy']],
  ])('reports a repository stream collected with %s', (_name, after) => {
    expect(streamed(after)).toEqual(['StreamedRowsCollected Exports.paths.streamAllBy 4']);
  });

  it.each([
    ['forEach', ['forEach']],
    ['limit before toList', ['limit', 'toList']],
    ['count', ['count']],
    ['use', ['use']],
  ])('allows a repository stream read with %s', (_name, after) => {
    expect(streamed(after)).toEqual([]);
  });

  it('allows a list result and a stream of a type that is not a repository', () => {
    expect(streamed(['toList'], { returnType: 'List<Row>' })).toEqual([]);
    expect(streamed(['toList'], { supers: [] })).toEqual([]);
  });
});

describe('StreamedRowsCollected without a declared result', () => {
  it('allows a repository function whose result type is not recorded', () => {
    expect(streamed(['toList'], { returnType: null })).toEqual([]);
  });
});

describe('StreamedRowsCollected without a resolvable call', () => {
  it.each([
    ['no chain after the call', undefined, {}],
    ['no receiver', ['toList'], { receiver: undefined }],
    ['a receiver of unknown type', ['toList'], { receiver: 'elsewhere' }],
  ])('allows %s', (_name, after, options) => {
    expect(streamed(after, options)).toEqual([]);
  });
});
