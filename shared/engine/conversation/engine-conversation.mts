import { spawn } from 'node:child_process';
import { once } from 'node:events';
import type { Readable } from 'node:stream';
import { text } from 'node:stream/consumers';
import { fieldOf, listOf } from '../../values/readers.mts';
import type { EngineEnvironment } from '../engine-run.mts';

export type EngineConversation = {
  readonly binary: string;
  readonly environment: EngineEnvironment;
  readonly timeoutMs: number;
  readonly request: unknown;
  /** One answer for each question, in their order. */
  readonly answer: (questions: readonly unknown[]) => Promise<readonly unknown[]>;
};

const QUESTIONS = '{"questions":';

async function* linesOf(stream: Readable): AsyncGenerator<string> {
  let parts: string[] = [];
  for await (const chunk of stream.setEncoding('utf8')) {
    const [head = '', ...others] = String(chunk).split('\n');
    parts.push(head);
    for (const line of others) {
      yield parts.join('');
      parts = [line];
    }
  }
}

function definedVariables(environment: EngineEnvironment): Record<string, string> {
  const entries = Object.entries(environment);
  return Object.fromEntries(
    entries.filter((entry): entry is [string, string] => entry[1] !== undefined),
  );
}

function endOf([status, signal]: readonly unknown[]): string {
  return typeof signal === 'string' ? signal : `status ${String(status)}`;
}

/**
 * Runs an engine command that reads its request from the first line of its input and may ask for what only Node can
 * tell: a line of questions, each time answered with a line, before the line with the result, which is returned.
 */
export async function engineConversation(
  command: string,
  { binary, environment, timeoutMs, request, answer }: EngineConversation,
): Promise<string> {
  const child = spawn(binary, [command], {
    env: definedVariables(environment),
    timeout: timeoutMs,
    killSignal: 'SIGKILL',
  });
  const closed = once(child, 'close');
  const stderr = text(child.stderr);
  child.stdin.on('error', () => child.stdout.resume());
  child.stdin.write(`${JSON.stringify(request)}\n`);
  let result: string | undefined;
  for await (const line of linesOf(child.stdout)) {
    if (line.startsWith(QUESTIONS)) {
      const answers = await answer(listOf(fieldOf(JSON.parse(line), 'questions')));
      child.stdin.write(`${JSON.stringify(answers)}\n`);
    } else {
      result = line;
    }
  }
  const ended: readonly unknown[] = await closed;
  if (ended[0] !== 0 || result === undefined) {
    throw new Error(`${command} ended with ${endOf(ended)}: ${(await stderr).trim()}`);
  }
  return result;
}
