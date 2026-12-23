import { describe, expect, it } from 'vitest';
import {
  file,
  findingFactory,
  fn,
  klass,
  parameter,
  springFindings,
  type Loose,
} from '../spring-test-facts.mts';

const MANIFEST = { spring: true, springClasspath: [] };
const scope = (id: number, k: string, rest: Loose = {}): Loose => ({ id, k, line: 1, ...rest });
const call = (line: number, name: string, receiver = 'session'): Loose => ({
  line,
  scope: 1,
  name,
  receiver,
  arguments: [],
});

function flushed(method: string, invocations: Loose[]): number {
  const source = file({
    imports: [{ path: 'org.hibernate.Session', all: false }],
    classes: [
      klass('Saver', { primaryParameters: [parameter('session', 'Session', { property: true })] }),
    ],
    functions: [fn(method, { owner: 'Saver', line: 3 })],
    scopes: [
      scope(0, 'class', { name: 'Saver', qualified: 'Saver' }),
      scope(1, 'fun', { parent: 0, name: method, line: 3 }),
    ],
    invocations,
    locals: [],
    catches: [],
    literals: [],
    nullReturns: [],
    exceptionUses: [],
    throws: [],
  });
  return springFindings([source], {
    finding: findingFactory(),
    manifest: MANIFEST,
    projectFiles: [source],
    projectRoot: '/nonexistent',
    javaRoots: [],
  }).filter(({ rule }) => rule === 'SpringDataNoFlush').length;
}

describe('Kotlin flushes that make a write visible at once', () => {
  it('skips a function that only flushes and says so in its name', () => {
    expect(flushed('flushNow', [call(4, 'flush')])).toBe(0);
    expect(flushed('flush', [call(4, 'flush')])).toBe(0);
  });

  it('skips a flush that a native query follows', () => {
    expect(flushed('store', [call(4, 'flush'), call(5, 'createNativeQuery')])).toBe(0);
  });

  it('reports other flushes', () => {
    expect(flushed('store', [call(4, 'flush')])).toBe(1);
    expect(flushed('flushNow', [call(4, 'persist'), call(5, 'flush')])).toBe(1);
    expect(flushed('store', [call(4, 'createNativeQuery'), call(5, 'flush')])).toBe(1);
  });
});

function unclearedModifying(method: string): number {
  const source = file({
    imports: [{ path: 'org.springframework.data.jpa.repository.Modifying', all: false }],
    classes: [klass('Ledgers', { kind: 'interface' })],
    functions: [
      fn(method, { owner: 'Ledgers', annotations: [{ name: 'Modifying', arguments: [] }] }),
    ],
    scopes: [scope(0, 'class', { name: 'Ledgers', qualified: 'Ledgers' })],
    invocations: [],
    locals: [],
    catches: [],
    literals: [],
    nullReturns: [],
    exceptionUses: [],
    throws: [],
  });
  return springFindings([source], {
    finding: findingFactory(),
    manifest: MANIFEST,
    projectFiles: [source],
    projectRoot: '/nonexistent',
    javaRoots: [],
  }).filter(({ rule }) => rule === 'SpringDataModifyingQuery').length;
}

describe('Kotlin derived deletes under @Modifying', () => {
  it('skips a derived delete and reports other modifying methods', () => {
    expect(unclearedModifying('deleteByOwnerId')).toBe(0);
    expect(unclearedModifying('removeExpiredByOwnerId')).toBe(0);
    expect(unclearedModifying('deleteById')).toBe(1);
    expect(unclearedModifying('archive')).toBe(1);
  });
});
