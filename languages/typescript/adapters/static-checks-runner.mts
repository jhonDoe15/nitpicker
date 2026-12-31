import { pathToFileURL } from 'node:url';
import path from 'node:path';
import { type StaticCheckOptions, parseArguments } from './static-checks/arguments.mts';
import type { Finding } from './static-checks/shared.mts';
import type { Environment } from '../../../shared/processes/environment.mts';
import { loadGraphReport } from './dependency-graph/project-dependency-graph.mts';
import { findingsOf } from './quality-areas/typed/tooling.mts';
import { readLayout } from '../preset/head-policy.mts';
import { existingRoots } from '../preset/layout.mts';
import type { AdapterOutput } from './typed/output/adapter-output.mts';
import { withTypeScriptHint } from './hints/tool-failure-hint.mts';
import { withInternalFrames } from '../../../shared/messages/crashes/internal-error.mts';
import { compactJsonLines, writePieces } from '../../../shared/values/json/pieces/json-pieces.mts';
import { fieldOf } from '../../../shared/values/readers.mts';

const invokedPath = process.argv[1];

export async function hostedRun(
  args: readonly string[],
  output: AdapterOutput,
  environment: Environment,
): Promise<number> {
  try {
    const options = parseArguments(args, environment);
    const findings = await runStaticCheck(options, environment);
    writePieces(compactJsonLines({ findings }), (text) => output.stdout.write(text));
    output.stdout.write('\n');
    return 0;
  } catch (failure) {
    const error = withTypeScriptHint(failure);
    output.stderr.write(
      `Static quality adapter failed: ${withInternalFrames(error.message, failure)}\n`,
    );
    return 2;
  }
}

if (
  invokedPath !== undefined &&
  import.meta.url === pathToFileURL(path.resolve(invokedPath)).href
) {
  const exitCode = await hostedRun(process.argv.slice(2), process, process.env);
  if (exitCode !== 0) {
    process.exitCode = exitCode;
  }
}

export async function runStaticCheck(
  options: StaticCheckOptions,
  environment: Environment,
): Promise<Finding[]> {
  switch (options.kind) {
    case 'prettier': {
      const { runPrettier } = await import('./static-checks/prettier.mts');
      return runPrettier({ ...options, environment });
    }
    case 'typecheck': {
      const { runTypecheck } = await import('./static-checks/typescript.mts');
      return runTypecheck({ ...options, environment });
    }
    case 'architecture':
      return runArchitecture(options);
    default:
      throw new Error(`Unsupported static check: ${options.kind}`);
  }
}

async function runArchitecture(options: StaticCheckOptions): Promise<Finding[]> {
  if (options.patterns.length === 0) {
    throw new Error('Architecture requires at least one --pattern');
  }
  const layout = readLayout();
  if (layout.projectCodeFiles(options.projectRoot).length === 0) {
    return [];
  }
  const patterns = existingRoots(options.projectRoot, options.patterns);
  if (patterns.length === 0) {
    return [];
  }
  const report = await loadGraphReport(
    {
      projectRoot: options.projectRoot,
      policyRoot: options.policyRoot,
      liveProjectRoot: options.liveProjectRoot,
      patterns,
      exclude: options.exclude,
      includeOnly: options.includeOnly,
      configRelativePath: options.configRelativePath,
      reportsConfigErrors: true,
    },
    options.analyzerName,
  );
  return findingsOf(fieldOf(JSON.parse(report), 'findings'));
}
