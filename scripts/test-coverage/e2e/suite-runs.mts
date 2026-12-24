import { setTimeout as delay } from 'node:timers/promises';
import { fieldOf, listOf } from '../../../shared/values/readers.mts';

export const SUITE_WORKFLOWS = ['java', 'kotlin', 'python', 'go', 'rust'].map(
  (language) => `${language}-e2e.yml`,
);

const POLL_MS = 60_000;
const DEADLINE_MS = 3_600_000;
const NO_COVERAGE = new Set<unknown>(['cancelled', 'skipped']);

export type SuiteRunsScript = {
  readonly github: {
    readonly rest: {
      readonly actions: {
        readonly listWorkflowRuns: (
          options: Readonly<Record<string, unknown>>,
        ) => Promise<{ readonly data: unknown }>;
      };
    };
  };
  readonly context: { readonly repo: Readonly<Record<string, string>> };
  readonly core: {
    readonly warning: (message: string) => void;
    readonly setOutput: (name: string, value: string) => void;
  };
  readonly headSha: string;
  readonly pollMs?: number;
  readonly deadlineMs?: number;
};

type Suite = { readonly run: string | undefined; readonly pending: boolean };

async function suiteRun(script: SuiteRunsScript, workflow: string): Promise<Suite> {
  const { data } = await script.github.rest.actions.listWorkflowRuns({
    ...script.context.repo,
    workflow_id: workflow,
    head_sha: script.headSha,
    per_page: 20,
  });
  const runs = listOf(fieldOf(data, 'workflow_runs')).filter(
    (run) => !NO_COVERAGE.has(fieldOf(run, 'conclusion')),
  );
  const finished = runs.find((run) => fieldOf(run, 'status') === 'completed');
  return finished === undefined
    ? { run: undefined, pending: runs.length > 0 }
    : { run: String(fieldOf(finished, 'id')), pending: false };
}

async function suiteRuns(script: SuiteRunsScript): Promise<(Suite & { workflow: string })[]> {
  return await Promise.all(
    SUITE_WORKFLOWS.map(async (workflow) => ({
      workflow,
      ...(await suiteRun(script, workflow)),
    })),
  );
}

function waitingFor(suites: readonly (Suite & { workflow: string })[]): string[] {
  return suites.filter((suite) => suite.pending).map((suite) => suite.workflow);
}

export async function recordedSuiteRuns(script: SuiteRunsScript): Promise<string[]> {
  const pollMs = script.pollMs ?? POLL_MS;
  const polls = Math.ceil((script.deadlineMs ?? DEADLINE_MS) / pollMs);
  let suites = await suiteRuns(script);
  for (const wait of Array.from({ length: polls }, () => pollMs)) {
    if (waitingFor(suites).length === 0) {
      break;
    }
    await delay(wait);
    suites = await suiteRuns(script);
  }
  const waiting = waitingFor(suites);
  if (waiting.length > 0) {
    script.core.warning(`Not waiting longer for ${waiting.join(', ')}`);
  }
  const runs = suites.flatMap((suite) => suite.run ?? []);
  script.core.setOutput('runs', runs.join(' '));
  return runs;
}
