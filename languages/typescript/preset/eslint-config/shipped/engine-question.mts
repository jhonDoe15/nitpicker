import { Readable } from 'node:stream';
import { findEngine } from '../../../../../shared/engine/engine-binary.mts';
import { runEngine } from '../../../../../shared/engine/engine-run.mts';
import type { Environment } from '../../../../../shared/processes/environment.mts';
import { parseJson } from '../../../../../shared/values/readers.mts';

const ENGINE_MESSAGE = /^nitpicker-engine: (?<message>.*)\n$/su;

type Question = {
  readonly command: string;
  readonly about: unknown;
  readonly told?: string;
};

/**
 * What the engine answers to a question on its stdin: `about` as JSON on the first line, then `told`, which is JSON
 * already. Without an engine, or when it fails, this throws.
 */
export async function engineAnswer(
  environment: Environment,
  { command, about, told = '' }: Question,
): Promise<unknown> {
  const run = await runEngine([command], {
    binary: findEngine(environment),
    input: Readable.from([`${JSON.stringify(about)}\n${told}`]),
  });
  if (run.status !== 0) {
    throw new Error(run.stderr.replace(ENGINE_MESSAGE, '$<message>'));
  }
  return parseJson(run.stdout);
}
