import { describe, expect, it } from 'vitest';
import { spotbugsResultOf } from './spotbugs-results.mts';

const FROM_RETURN = 'NP_NULL_ON_SOME_PATH_FROM_RETURN_VALUE';

describe('spotbugsResultOf for a null return value', () => {
  it('places it on the called method in the file of the reading class', () => {
    const result = spotbugsResultOf({
      file: '/src/q/H.java',
      rule: FROM_RETURN,
      line: 9,
      message: '',
      symbol: 'function:p.X.nul()|q@X.nul()',
      priority: 2,
      arguments: ['q.H.h()'],
    });

    expect([result.level, result.locations[0].physicalLocation.artifactLocation.uri]).toStrictEqual(
      ['warning', 'q/H.java'],
    );
    expect(result.locations[0].logicalLocations[0]).toStrictEqual({
      name: 'X.nul()',
      kind: 'function',
      fullyQualifiedName: 'p.X.nul()',
    });
  });

  it('places it under the class of the reading method when stored in a field', () => {
    const result = spotbugsResultOf({
      file: '/src/q/H.java',
      rule: FROM_RETURN,
      line: 9,
      message: '',
      symbol: 'member:p.X.nf',
      priority: 2,
      arguments: ['q.H.h(X)'],
    });

    expect(result.locations[0].logicalLocations[0]).toStrictEqual({
      name: 'p.X.nf',
      kind: 'member',
      fullyQualifiedName: 'q.H.nf',
    });
  });
});

describe('spotbugsResultOf for null handed to a parameter', () => {
  it('names an unnamed value after the method that declares the parameter', () => {
    const result = spotbugsResultOf({
      file: '/src/p/Cases.java',
      rule: 'NP_NULL_PARAM_DEREF_ALL_TARGETS_DANGEROUS',
      line: 56,
      message: '',
      symbol: 'function:java.io.Writer.write(String)|p@java.io.Writer.write(String)',
      priority: 2,
      arguments: ['java.io.BufferedWriter.write(String)', 'p.Cases.jdkWrite(BufferedWriter)'],
    });

    expect([result.level, result.message.text]).toStrictEqual([
      'error',
      'Method call passes null for non-null parameter',
    ]);
    expect(result.locations[0].logicalLocations[0]).toStrictEqual({
      name: 'java.io.Writer.write(String)',
      kind: 'function',
      fullyQualifiedName: 'java.io.Writer.write(String)',
    });
  });

  it('names a local under the called method and keeps the caller first for the non-virtual call', () => {
    const result = spotbugsResultOf({
      file: '/src/p/L.java',
      rule: 'NP_NULL_PARAM_DEREF_NONVIRTUAL',
      line: 20,
      message: '',
      symbol: 'variable:p.X.deref(X)#z|p',
      priority: 1,
      arguments: ['p.L.l17(X)', 'X.deref(X)'],
    });

    expect([result.message.text, result.message.arguments]).toStrictEqual([
      'Non-virtual method call passes null for non-null parameter',
      ['p.L.l17(X)', 'X.deref(X)'],
    ]);
    expect(result.locations[0].logicalLocations[0]).toStrictEqual({
      name: 'z',
      kind: 'variable',
      fullyQualifiedName: 'p.X.deref(X)#z',
    });
  });

  it('names a field of another class under the class that reads it, the caller of a non-virtual call', () => {
    const result = spotbugsResultOf({
      file: '/src/r/R.java',
      rule: 'NP_NULL_PARAM_DEREF_NONVIRTUAL',
      line: 6,
      message: '',
      symbol: 'member:p.D.sf',
      priority: 1,
      arguments: ['r.R.b()', 'p.D.stat(String)'],
    });

    expect(result.locations[0].physicalLocation.artifactLocation.uri).toBe('r/R.java');
    expect(result.locations[0].logicalLocations[0]).toStrictEqual({
      name: 'p.D.sf',
      kind: 'member',
      fullyQualifiedName: 'r.R.sf',
    });
  });

  it('names a field of another class under the calling method listed last', () => {
    const result = spotbugsResultOf({
      file: '/src/p/M.java',
      rule: 'NP_NULL_PARAM_DEREF_ALL_TARGETS_DANGEROUS',
      line: 24,
      message: '',
      symbol: 'member:p.D.f',
      priority: 2,
      arguments: ['D.inst(String)', 'p.M.t(boolean)'],
    });

    expect(result.locations[0].logicalLocations[0]).toStrictEqual({
      name: 'D.f',
      kind: 'member',
      fullyQualifiedName: 'p.M.f',
    });
  });

  it('writes a documented tri-state Boolean as a note', () => {
    const finding = {
      file: '/src/p/q/A.java',
      rule: 'NP_BOOLEAN_RETURN_NULL',
      line: 7,
      message: 'p.q.A.flag() has Boolean return type and returns explicit null',
      symbol: 'function:p.q.A.flag()',
    };

    expect(spotbugsResultOf({ ...finding, priority: 2 }).level).toBe('warning');
    expect(spotbugsResultOf({ ...finding, priority: 3 }).level).toBe('note');
  });
});
