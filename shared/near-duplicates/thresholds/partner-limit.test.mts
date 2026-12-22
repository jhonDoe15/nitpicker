import { describe, expect, it } from 'vitest';
import { partnerLimit } from './partner-limit.mts';
import { THRESHOLDS } from './thresholds.mts';

describe('the number of partners a function is compared with', () => {
  it('is the whole group up to a full bucket and a few neighbours beyond it', () => {
    expect([partnerLimit(THRESHOLDS.fullBucket), partnerLimit(THRESHOLDS.fullBucket + 1)]).toEqual([
      THRESHOLDS.fullBucket,
      THRESHOLDS.bucketNeighbours,
    ]);
  });
});
