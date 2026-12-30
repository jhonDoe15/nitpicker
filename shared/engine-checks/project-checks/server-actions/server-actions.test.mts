import { describe, expect, it } from 'vitest';
import type { EngineHooks } from '../../../engine/engine-run.mts';
import type { Finding } from '../../../values/findings.mts';
import { projectCheckFindings, type ProjectCheckRequest } from '../engine-rule-findings.mts';
import { answering, requestFor } from '../test-support/engine-answer.mts';
import { serverActionCheck } from './server-actions.mts';

const FILE = 'src/actions/posts.ts';
const REQUEST = requestFor([FILE]);

function rowOf(subject: string, message: string) {
  return { rule: 'server-action-without-auth', file: FILE, line: 7, message, data: { subject } };
}

function serverActionFindings(request: ProjectCheckRequest, hooks: EngineHooks): Finding[] {
  return projectCheckFindings(request.environment, [serverActionCheck(request)], hooks).flat();
}

describe('the check for server actions', () => {
  it('reports each action the engine names', () => {
    const found = serverActionFindings(REQUEST, answering({ findings: [rowOf('drop', 'open')] }));
    expect(found).toEqual([
      {
        tool: 'structure',
        rule: 'server-action-without-auth',
        classification: 'descriptive',
        identity: 'server-action-without-auth:d90ee9ccf6bea1d2942a7b21',
        path: FILE,
        location: { line: 7 },
        message:
          'open If this is intended, add {"rule":"server-action-without-auth","paths":["src/actions/posts.ts"],' +
          '"reason":"..."} to "exceptions" in nitpicker.config.json.',
      },
    ]);
  });

  it('knows an action again by its name, whatever the message says', () => {
    const identities = [rowOf('drop', 'one'), rowOf('drop', 'two'), rowOf('rename', 'one')]
      .flatMap((row) => serverActionFindings(REQUEST, answering({ findings: [row] })))
      .map(({ identity }) => identity);
    expect(identities[0]).toBe(identities[1]);
    expect(identities[2]).not.toBe(identities[0]);
  });

  it('keeps an excepted file quiet', () => {
    const exceptions = [{ paths: [FILE], rule: 'server-action-without-auth', reason: 'internal' }];
    const answer = answering({ findings: [rowOf('drop', 'open')] });
    expect(serverActionFindings({ ...REQUEST, exceptions }, answer)).toEqual([]);
  });
});
