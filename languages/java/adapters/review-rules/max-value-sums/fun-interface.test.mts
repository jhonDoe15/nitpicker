import { describe, expect, it } from 'vitest';
import { PROJECT, useTempProjects } from '../test-support/temp-projects.mts';
import { readMaxValueFindings } from './max-value-sums.mts';

const projectWith = useTempProjects('nitpicker-jvm-max-fun-interface-');

describe('Kotlin sums inside a fun interface', () => {
  it('reads the default of a helper declared before the abstract method', () => {
    const source = [
      'package shop',
      'fun interface Op {',
      '    fun helper(data: ByteArray, width: Int = Int.MAX_VALUE, start: Int = 1): ByteArray =',
      '        data.copyOfRange(start, start + width)',
      '    fun apply(x: Int)',
      '}',
      '',
    ].join('\n');
    const root = projectWith({ 'src/main/kotlin/shop/Op.kt': source });

    expect(
      readMaxValueFindings(root, { projects: [PROJECT], kotlin: true }).map(
        ({ location }) => location.line,
      ),
    ).toEqual([4]);
  });
});
