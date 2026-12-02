import { vi } from 'vitest';
import type { ChangedFile, WorkflowScript } from '../ci/workflow-script.mts';

/** What a changes job sees: the event, the pull request's files and labels, or why listing failed. */
export type ActionsRun = {
  readonly eventName: string;
  readonly files?: readonly ChangedFile[];
  readonly failure?: unknown;
  readonly labels?: readonly string[];
};

/**
 * The `github`, `context` and `core` that actions/github-script hands a changes job, for pull
 * request 7 of owner/repo; `calls` records each listing, notice, warning and output in order.
 */
export function actionsScript(
  workflow: string,
  { eventName, files, failure, labels }: ActionsRun,
): { calls: unknown[][]; script: WorkflowScript } {
  const calls: unknown[][] = [];
  const listingFails = vi.fn<() => Promise<readonly ChangedFile[]>>().mockRejectedValue(failure);
  const github = {
    rest: { pulls: { listFiles: 'listFiles' } },
    paginate: (method: unknown, options: Readonly<Record<string, unknown>>) => {
      calls.push(['paginate', method, options]);
      return failure === undefined ? Promise.resolve(files ?? []) : listingFails();
    },
  };
  const pullRequest = {
    number: 7,
    changed_files: files?.length ?? 0,
    ...(labels === undefined ? {} : { labels: labels.map((name) => ({ name })) }),
  };
  const context = {
    eventName,
    repo: { owner: 'owner', repo: 'repo' },
    payload: { pull_request: pullRequest },
  };
  const core = {
    notice: (text: string) => {
      calls.push(['notice', text]);
    },
    warning: (text: string) => {
      calls.push(['warning', text]);
    },
    setOutput: (name: string, value: string) => {
      calls.push(['setOutput', name, value]);
    },
  };
  return { calls, script: { github, context, core, workflow } };
}
