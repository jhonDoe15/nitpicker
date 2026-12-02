import type { Language } from './selector/areas.mts';

export type ChangedFile = { readonly filename: string; readonly previous_filename?: string };

export type Changes = {
  readonly entries: readonly (readonly string[])[];
  readonly total: number | undefined;
};

export type Selection = { readonly run: boolean; readonly reason: string };

export type Suite = 'unit' | Language;

/** The files and shards a suite's jobs run; `files` is undefined when the whole suite runs. */
export type SuiteSelection = Selection & {
  readonly files: readonly string[] | undefined;
  readonly shards: readonly number[];
};

export const PULL_REQUEST = 'pull_request';

export type WorkflowScript = {
  readonly github: {
    readonly rest: { readonly pulls: { readonly listFiles: unknown } };
    readonly paginate: (
      method: unknown,
      options: Readonly<Record<string, unknown>>,
    ) => Promise<readonly ChangedFile[]>;
  };
  readonly context: {
    readonly eventName: string;
    readonly repo: { readonly owner: string; readonly repo: string };
    readonly payload: {
      readonly pull_request?: {
        readonly number: number;
        readonly changed_files: number;
        readonly labels?: readonly { readonly name: string }[];
      };
    };
  };
  readonly core: {
    readonly notice: (message: string) => void;
    readonly warning: (message: string) => void;
    readonly setOutput: (name: string, value: string) => void;
  };
  readonly workflow: string;
  /** With a suite, the jobs run the tests that the change can affect instead of the push paths. */
  readonly suite?: Suite;
  /** The number of shards of the suite's matrix. */
  readonly shards?: number;
};

/** The files a pull request changes, with a renamed file's old path; undefined if GitHub fails. */
export async function listChanges({
  github,
  context,
  core,
}: WorkflowScript): Promise<Changes | undefined> {
  const pullRequest = context.payload.pull_request;
  try {
    const files = await github.paginate(github.rest.pulls.listFiles, {
      ...context.repo,
      pull_number: pullRequest?.number,
      per_page: 100,
    });
    return {
      entries: files.map((file) => [file.filename, file.previous_filename ?? ''].filter(Boolean)),
      total: pullRequest?.changed_files,
    };
  } catch (error) {
    core.warning(
      `Listing the pull request's files failed: ${error instanceof Error ? error.message : String(error)}`,
    );
    return undefined;
  }
}
