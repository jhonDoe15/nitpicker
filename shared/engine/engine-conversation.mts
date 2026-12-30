import { spawn } from 'node:child_process';
import { once } from 'node:events';
import type { Readable } from 'node:stream';
import { fieldOf, listOf } from '../values/readers.mts';
import type { EngineEnvironment } from './engine-run.mts';

export type EngineConversation = {
  readonly binary: string;
  readonly environment: EngineEnvironment;
  readonly timeoutMs: number;
  readonly request: unknown;
  /** One answer for each question, in their order. */
  readonly answer: (questions: readonly unknown[]) => Promise<readonly unknown[]>;
};

const LINE_END = 0x0a;
const QUESTIONS = '{"questions":';

async function* linesOf(stream: Readable): AsyncGenerator<string> {
  let parts: Buffer[] = [];
  for await (const chunk of stream) {
    let rest = Buffer.from(chunk);
    for (let end = rest.indexOf(LINE_END); end >= 0; end = rest.indexOf(LINE_END)) {
      yield Buffer.concat([...parts, rest.subarray(0, end)]).toString('utf8');
      parts = [];
      rest = rest.subarray(end + 1);
    }
    parts.push(rest);
  }
}

async function textOfStream(stream: Readable): Promise<string> {
  const chunks: Buffer[] = [];
  for await (const chunk of stream) {
    chunks.push(Buffer.from(chunk));
  }
  return Buffer.concat(chunks).toString('utf8');
}

function definedVariables(environment: EngineEnvironment): Record<string, string> {
  const entries = Object.entries(environment);
  return Object.fromEntries(
    entries.filter((entry): entry is [string, string] => entry[1] !== undefined),
  );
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
  const stderr = textOfStream(child.stderr);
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
  const [status, signal]: unknown[] = await closed;
  if (status !== 0 || result === undefined) {
    const end = typeof signal === 'string' ? signal : `status ${String(status)}`;
    throw new Error(`${command} ended with ${end}: ${(await stderr).trim()}`);
  }
  return result;
}
