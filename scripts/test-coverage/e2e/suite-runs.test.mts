import { describe, expect, it } from 'vitest';
import { SUITE_WORKFLOWS, recordedSuiteRuns } from './suite-runs.mts';

type Run = { readonly id: number; readonly status: string; readonly conclusion: string | null };

const done = (id: number, conclusion = 'success'): Run => ({
  id,
  status: 'completed',
  conclusion,
});
const running = (id: number): Run => ({ id, status: 'in_progress', conclusion: null });

function scriptWith(
  answer: (workflow: string, call: number) => readonly Run[],
  timing: { readonly pollMs?: number; readonly deadlineMs?: number } = {
    pollMs: 1,
    deadlineMs: 1000,
  },
) {
  const calls = new Map<string, number>();
  const warnings: string[] = [];
  const outputs: Record<string, string> = {};
  const listWorkflowRuns = (options: Readonly<Record<string, unknown>>) => {
    const workflow = String(options['workflow_id']);
    const call = (calls.get(workflow) ?? 0) + 1;
    calls.set(workflow, call);
    return Promise.resolve({ data: { workflow_runs: answer(workflow, call) } });
  };
  const script = {
    github: { rest: { actions: { listWorkflowRuns } } },
    context: { repo: { owner: 'owner', repo: 'repository' } },
    core: {
      warning: (message: string) => warnings.push(message),
      setOutput: (name: string, value: string) => {
        outputs[name] = value;
      },
    },
    headSha: 'abc',
    ...timing,
  };
  return { script, warnings, outputs };
}

describe('the end-to-end runs of a commit', () => {
  it('takes the newest finished run of each suite, failed or not', async () => {
    const { script, warnings, outputs } = scriptWith((workflow) =>
      workflow === 'java-e2e.yml' ? [done(9, 'cancelled'), done(2, 'failure'), done(1)] : [],
    );

    await expect(recordedSuiteRuns(script)).resolves.toEqual(['2']);
    expect([outputs, warnings]).toEqual([{ runs: '2' }, []]);
  });

  it('waits for a run that has not finished', async () => {
    const { script, outputs } = scriptWith((workflow, call) =>
      workflow === 'go-e2e.yml' ? [call < 3 ? running(4) : done(4)] : [],
    );

    await recordedSuiteRuns(script);

    expect(outputs).toEqual({ runs: '4' });
  });

  it('stops waiting at the deadline and says for which suites', async () => {
    const { script, warnings, outputs } = scriptWith((workflow) =>
      workflow === 'rust-e2e.yml' ? [running(5)] : [done(6)],
    );

    await recordedSuiteRuns({ ...script, deadlineMs: 0 });

    expect(warnings).toEqual(['Not waiting longer for rust-e2e.yml']);
    expect(outputs['runs']?.split(' ')).toHaveLength(SUITE_WORKFLOWS.length - 1);
  });

  it('asks once, with its own timing, when every suite has finished', async () => {
    const { script, outputs } = scriptWith(() => [done(7)], {});

    await recordedSuiteRuns(script);

    expect(outputs['runs']?.split(' ')).toEqual(SUITE_WORKFLOWS.map(() => '7'));
  });
});
