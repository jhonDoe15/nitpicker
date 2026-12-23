import { describe, expect, it } from 'vitest';
import { fixtureFacts, ref } from '../../test-support/design-facts-support.mts';

describe('design facts: members that only refuse', () => {
  it('marks a body that only throws that it is not supported', () => {
    const refusing = fixtureFacts('refusals')
      .callables.filter((callable) => callable['refuses'] === true)
      .map(({ id }) => id)
      .toSorted();

    expect(refusing).toEqual([
      ref('store/ArchiveStorage.java', 'ArchiveStorage.write'),
      ref('store/MemoryStorage.java', 'MemoryStorage.flush'),
      ref('store/SnapshotStorage.java', 'SnapshotStorage.write'),
    ]);
  });
});
