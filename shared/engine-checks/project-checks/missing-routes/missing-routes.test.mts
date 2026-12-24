import { describe, expect, it } from 'vitest';
import { missingRouteFindings } from './missing-routes.mts';
import { answering, requestFor } from '../test-support/engine-answer.mts';

const FILE = 'src/services/documents.ts';
const REQUEST = requestFor([FILE]);

function rowOf(subject: string, message: string) {
  return { rule: 'request-without-route', file: FILE, line: 7, message, data: { subject } };
}

describe('missingRouteFindings', () => {
  it('reports each request the engine names', () => {
    const found = missingRouteFindings(
      REQUEST,
      answering({ findings: [rowOf('/api/teams', 'gone')] }),
    );
    expect(found).toMatchObject([
      { tool: 'structure', rule: 'request-without-route', path: FILE, location: { line: 7 } },
    ]);
  });

  it('knows a request again by its method and address, whatever the message says', () => {
    const rows = [
      rowOf('PATCH /api/a', 'one'),
      rowOf('PATCH /api/a', 'two'),
      rowOf('/api/a', 'one'),
    ];
    const identities = rows
      .flatMap((row) => missingRouteFindings(REQUEST, answering({ findings: [row] })))
      .map(({ identity }) => identity);
    expect(identities[0]).toBe(identities[1]);
    expect(identities[2]).not.toBe(identities[0]);
  });

  it('keeps an excepted file quiet', () => {
    const exceptions = [{ paths: [FILE], rule: 'request-without-route', reason: 'proxied' }];
    const answer = answering({ findings: [rowOf('/api/teams', 'gone')] });
    expect(missingRouteFindings({ ...REQUEST, exceptions }, answer)).toEqual([]);
  });
});
