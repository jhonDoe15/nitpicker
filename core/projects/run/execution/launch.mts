import { existsSync, readFileSync } from 'node:fs';
import { fieldOf, messageOf } from '../../../../shared/values/readers.mts';
import type { CliOptions, TextOutput } from '../../../cli-context.mts';
import type { ProjectCli } from '../../project-types.mts';
import { present } from '../../../../shared/near-duplicates/tree/nodes.mts';

export type ProjectJob = {
  readonly input: {
    readonly arguments_: readonly string[];
    readonly environment: NodeJS.ProcessEnv;
    readonly interactive: boolean;
    readonly workingDirectory: string | undefined;
  };
  readonly indexFile: string | undefined;
  readonly scope: unknown;
  readonly options: CliOptions;
  readonly extraCli: ProjectCli;
  readonly resultFile: string;
};

export type Launch = {
  readonly label: string;
  readonly job: ProjectJob;
};

export type Finished = {
  readonly stdout: string;
  readonly stderr: string;
  readonly exitCode: number;
  readonly error?: string;
};

export type Settled = Pick<Finished, 'exitCode' | 'error'>;
export type Labelled = { readonly write: (chunk: Buffer) => void; readonly flush: () => void };
export type ReadResult = { readonly result: unknown } | { readonly unreadable: string };

export const PROGRESS_DESCRIPTOR = 3;
const PREFIX = 'nitpicker: ';
export const PROJECT_RUN_TIMEOUT_MS = 6 * 60 * 60 * 1000;

export function labelledLines(label: string, progress: TextOutput): Labelled {
  let pending = '';
  function emit(line: string): void {
    const text = line.startsWith(PREFIX) ? line.slice(PREFIX.length) : line;
    progress.write(`${PREFIX}[${label}] ${text}\n`);
  }
  return {
    write: (chunk) => {
      const lines = `${pending}${chunk.toString('utf8')}`.split('\n');
      pending = present(lines.pop());
      for (const line of lines) {
        emit(line);
      }
    },
    flush: () => {
      if (pending !== '') {
        emit(pending);
        pending = '';
      }
    },
  };
}

export function readResult(resultFile: string): ReadResult {
  try {
    return { result: JSON.parse(readFileSync(resultFile, 'utf8')) };
  } catch (error) {
    return { unreadable: messageOf(error) };
  }
}

export function settledOf(resultFile: string, ending: string): Settled {
  if (!existsSync(resultFile)) {
    return { exitCode: 2, error: `the project run stopped with ${ending} before it finished` };
  }
  const read = readResult(resultFile);
  if ('unreadable' in read) {
    const reason = `the project run stopped with ${ending} and left an unreadable result`;
    return { exitCode: 2, error: `${reason}: ${read.unreadable}` };
  }
  const error = fieldOf(read.result, 'error');
  const exitCode = fieldOf(read.result, 'exitCode');
  return typeof error === 'string'
    ? { exitCode: 2, error }
    : { exitCode: typeof exitCode === 'number' ? exitCode : 2 };
}
