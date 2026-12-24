import { describe, expect, it } from 'vitest';
import { javaOutline } from '../../source/frames/java-members.mts';
import { defined } from '../../builds/test-support/defined.mts';
import { typeSites } from './lock-sites.mts';

function sites(members: string) {
  const text = `class Shop {\n${members}\n}`;
  return typeSites(text, defined(javaOutline(text)[0])).map(({ key, end }) => [
    key,
    text.slice(end, end + 8).trim(),
  ]);
}

const keys = (members: string) => sites(members).map(([key]) => key);

describe('the lock sites of a type', () => {
  it('names the lock of a static synchronized method by its class', () => {
    expect(keys('static synchronized void a() { }')).toEqual(['Shop.class']);
  });

  it('keeps the class name on a lock that is the class or its instance', () => {
    expect(keys('void a() { synchronized (Shop.class) { } synchronized (Shop.this) { } }')).toEqual(
      ['Shop.class', 'Shop.this'],
    );
  });

  it('takes no lock from a synchronized block that is cut off', () => {
    expect(keys('void a() { synchronized (((( }')).toEqual([]);
    expect(keys('void a() { synchronized (lock) }')).toEqual([]);
  });

  it('takes no lock on a local variable', () => {
    expect(keys('void a() { Lock local = make(); local.lock(); local.unlock(); }')).toEqual([]);
  });

  it('holds a lock to the end of the method when it is never released', () => {
    expect(sites('void a() { gate.lock(); run(); }')).toEqual([['gate', '}\n}']]);
  });
});
