import { readFileSync, realpathSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { pathToFileURL } from 'node:url';
import { styleText } from 'node:util';
import { fieldOf, listOf, optionalText, textOf } from '../../../../../shared/values/readers.mts';
import { seedTreesFrom } from '../../../../../shared/project-files/seeded/seeded-trees.mts';
import { ENGINE_SWITCH } from '../engine-extract/engine-dependencies.mts';
import { type GraphRequest, cliSettings, property } from './cli-steps.mts';
import { cruiseGraph } from './cruise-steps.mts';
import { cruiserAt } from './cruiser-source.mts';
import { REGISTER_HOOKS } from '../shared-graph/cruiser-process.mts';

type TextSink = { readonly write: (text: string) => unknown };
type GraphOutput = { readonly stdout: TextSink; readonly stderr: TextSink };

type SeededRequest = GraphRequest & { readonly treeSeed: string | undefined };

const STDOUT_DESCRIPTOR = 1;
const STDERR_DESCRIPTOR = 2;

function parsedRequest(text: string): unknown {
  try {
    return JSON.parse(text);
  } catch (error) {
    throw new Error('The import graph request is not valid JSON', { cause: error });
  }
}

function requestOf(file: string): SeededRequest {
  const parsed = parsedRequest(readFileSync(file, 'utf8'));
  return {
    cruiser: textOf(fieldOf(parsed, 'cruiser')),
    patterns: listOf(fieldOf(parsed, 'patterns')).map(textOf),
    config: textOf(fieldOf(parsed, 'config')),
    exclude: optionalText(fieldOf(parsed, 'exclude')),
    includeOnly: optionalText(fieldOf(parsed, 'includeOnly')),
    treeSeed: optionalText(fieldOf(parsed, 'treeSeed')),
  };
}

async function graphText(request: GraphRequest): Promise<string> {
  const cruiser = cruiserAt(path.resolve(request.cruiser));
  const settings = await cliSettings(request, cruiser);
  const ownSteps = process.env[ENGINE_SWITCH] !== 'off';
  return cruiseGraph({ patterns: request.patterns, settings, ownSteps }, cruiser);
}

function failureText(error: unknown): string {
  return `\n  ${styleText('red', 'ERROR')}: ${String(property(error, 'message'))}\n`;
}

async function reportedRun(build: () => Promise<string>, output: GraphOutput): Promise<number> {
  try {
    output.stdout.write(await build());
    return 0;
  } catch (error) {
    output.stderr.write(failureText(error));
    return 1;
  }
}

function graphRun(requestFile: string, output: GraphOutput): Promise<number> {
  return reportedRun(() => {
    const request = requestOf(requestFile);
    seedTreesFrom(request.treeSeed);
    return graphText(request);
  }, output);
}

/** Builds a graph in this process, which must already be in the folder to cruise and reads its own file listing. */
export async function graphRunHere(request: GraphRequest, output: GraphOutput): Promise<number> {
  await import(REGISTER_HOOKS);
  return reportedRun(() => graphText(request), output);
}

/** Builds one package's graph in a host that serves several packages: the hooks are registered once per host. */
export async function hostedRun(args: readonly string[], output: GraphOutput): Promise<number> {
  await import(REGISTER_HOOKS);
  try {
    return await graphRun(textOf(args[0]), output);
  } finally {
    seedTreesFrom(undefined);
  }
}

function isInvoked(): boolean {
  const invoked = process.argv[1];
  return invoked !== undefined && import.meta.url === pathToFileURL(realpathSync(invoked)).href;
}

if (isInvoked()) {
  process.exitCode = await graphRun(textOf(process.argv[2]), {
    stdout: {
      write(text: string): void {
        writeFileSync(STDOUT_DESCRIPTOR, text);
      },
    },
    stderr: {
      write(text: string): void {
        writeFileSync(STDERR_DESCRIPTOR, text);
      },
    },
  });
}
