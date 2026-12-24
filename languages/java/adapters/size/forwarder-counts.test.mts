import { describe, expect, it } from 'vitest';
import { useTempProjects } from '../../../../shared/test-support/temp-projects.mts';
import { forwarderCounts } from './forwarder-counts.mts';

const FILE = 'src/main/java/shop/Carts.java';
const SOURCE = `package shop;

class Carts implements Store {
  private Store delegate;

  @Override
  public void save(Cart cart) {
    delegate.save(cart);
  }

  @Override
  public void clear() {
    delegate.clear();
    audit();
  }
}
`;
const projectWith = useTempProjects('nitpicker-forwarder-counts-');

describe('forwarderCounts', () => {
  it('does not count a method that only forwards to a delegate', () => {
    const root = projectWith({ [FILE]: SOURCE });

    expect(forwarderCounts()({ file: FILE, methods: 2, start: 3 }, root)).toEqual({ methods: 1 });
  });

  it('keeps the reported count without a source to read', () => {
    const root = projectWith({ [FILE]: SOURCE });
    const counts = forwarderCounts();

    expect([
      counts({ file: 'src/main/java/shop/Gone.java', methods: 2, start: 3 }, root),
      counts({ file: FILE, methods: 2, start: 3 }, undefined),
      counts({ file: 'Carts.kt', methods: 2, start: 3 }, root),
    ]).toEqual([{}, {}, {}]);
  });
});
