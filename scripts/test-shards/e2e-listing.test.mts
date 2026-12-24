import { describe, expect, it } from 'vitest';
import { failureText, listCases, listedCases, requestedLanguages } from './verify-e2e-shards.mts';
import { SUITES, suiteFlag } from './e2e-gates.mts';

const LISTING_TIMEOUT_MS = 120_000;
const OWN_FILE = 'scripts/test-shards/e2e-listing.test.mts';

describe('the case listing of a suite', () => {
  it.each([
    [{ stderr: 'broke', stdout: 'out' }, 'broke'],
    [{ stderr: '', stdout: 'out' }, 'out'],
    [{ message: 'timed out' }, 'timed out'],
    ['plain', 'plain'],
  ])('describes the failure %o', (failure, text) => {
    expect(failureText(failure)).toBe(text);
  });

  it.each([
    ['{}', 'must print an array'],
    ['[null]', 'must name the file and name'],
    ['[{"file":"a"}]', 'must name the file and name'],
  ])('refuses the output %s', (output, message) => {
    expect(() => listedCases(output)).toThrow(message);
  });

  it(
    'lists the cases of a file, with and without a suite flag',
    async () => {
      const [unflagged, flagged] = await Promise.all([
        listCases([OWN_FILE]),
        listCases([OWN_FILE], suiteFlag('java')),
      ]);

      expect(flagged).toEqual([]);
      expect(unflagged.map(({ file }) => file)).toContain(OWN_FILE);
    },
    LISTING_TIMEOUT_MS,
  );

  it(
    'fails with what Vitest printed',
    async () => {
      await expect(listCases(['--config', 'no-such-config.mts'])).rejects.toThrow('no-such-config');
    },
    LISTING_TIMEOUT_MS,
  );

  it('checks every suite unless some are named, and refuses another', () => {
    expect(requestedLanguages([])).toEqual(SUITES);
    expect(requestedLanguages(['java'])).toEqual(['java']);
    expect(() => requestedLanguages(['cobol'])).toThrow('the E2E suites are');
  });
});
