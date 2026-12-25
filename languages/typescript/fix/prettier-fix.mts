import path from 'node:path';
import { staticChecks } from '../preset/quality-checks.mts';
import { usesLayeredPrettier as untypedUsesLayeredPrettier } from '../preset/head-policy.mts';
import { fileURLToPath } from 'node:url';
import { PACKAGE_ROOT } from '../../../core/tooling/tool-resolution.mts';
import { checkoutModuleUrl } from '../../../shared/paths/checkout-module.mts';
import { fieldOf, textOf, parseJson } from '../../../shared/values/readers.mts';
import type { FixFile, FixSettings, FixStep } from '../../../core/fix/typed/fix-types.mts';
import { fixerError, runFixCommand } from '../../../core/fix/tool-steps/commands/fix-command.mts';
import { formatNotes } from '../../../core/fix/tool-steps/fix-notes.mts';
import { rewriteFormatted } from '../../../core/fix/tool-steps/format-rewrite.mts';

const usesLayeredPrettier: (environment: NodeJS.ProcessEnv) => boolean = untypedUsesLayeredPrettier;

type PrettierSettings = Pick<
  FixSettings,
  'projectRoot' | 'repositoryRoot' | 'allFiles' | 'executeFixCommand' | 'writer'
> & { readonly policyEnvironment: NodeJS.ProcessEnv };
type Formatted = {
  readonly formatted: Map<string, string>;
  readonly unformattable: string[];
};
type Formatter = (sources: ReadonlyMap<string, string>) => Formatted;
type PrettierFile = FixFile & { readonly basePath?: string };

export function prettierCheck(checks: typeof staticChecks): {
  readonly config: string;
  readonly ignore: string;
} {
  const found = checks.find((check) => check.name === 'prettier-format');
  if (found === undefined) {
    throw new Error('The prettier-format check is not defined');
  }
  return {
    config: found.configRelativePath ?? '',
    ignore: textOf(found.ignoreRelativePath),
  };
}

const prettierPolicy = prettierCheck(staticChecks);

const RUNNER = fileURLToPath(
  checkoutModuleUrl(new URL('./prettier-base/prettier-base-runner.mjs', import.meta.url)),
);

const REPORT_EXCERPT_LENGTH = 200;

function reportedResults(stdout: string): readonly unknown[] {
  try {
    return stdout
      .split(/\r?\n/u)
      .filter((line) => line !== '')
      .map((line) => parseJson(line));
  } catch (error) {
    throw new Error('Prettier returned invalid JSON', { cause: error });
  }
}

export function parseResults(stdout: string, expectedCount: number): readonly unknown[] {
  const results = reportedResults(stdout);
  if (results.length !== expectedCount) {
    throw new Error(
      `Prettier returned an unexpected report: ${stdout.slice(-REPORT_EXCERPT_LENGTH)}`,
    );
  }
  const failed = results.find((result) => fieldOf(result, 'error') !== undefined);
  if (failed !== undefined) {
    throw new Error(
      `Prettier could not format ${textOf(fieldOf(failed, 'path'))}: ${textOf(fieldOf(failed, 'error'))}`,
    );
  }
  return results;
}

function prettierFormatter(
  settings: PrettierSettings,
  operation: string,
  filePathOf: (name: string) => string,
): Formatter {
  const { projectRoot, policyEnvironment, executeFixCommand } = settings;
  return (sources) => {
    const result = runFixCommand({
      operation,
      command: process.execPath,
      args: [
        RUNNER,
        path.join(PACKAGE_ROOT, prettierPolicy.config),
        path.join(PACKAGE_ROOT, prettierPolicy.ignore),
      ],
      cwd: projectRoot,
      acceptedStatuses: [0],
      environment: policyEnvironment,
      input: JSON.stringify({
        projectRoot,
        layered: usesLayeredPrettier(policyEnvironment),
        files: [...sources].map(([name, source]) => ({
          path: name,
          filePath: path.join(projectRoot, filePathOf(name)),
          source,
        })),
      }),
      executeFixCommand,
    });
    const results = parseResults(result.stdout, sources.size);
    return {
      formatted: new Map(
        results.flatMap((result): [string, string][] => {
          const formatted = fieldOf(result, 'formatted');
          return typeof formatted === 'string'
            ? [[textOf(fieldOf(result, 'path')), formatted]]
            : [];
        }),
      ),
      unformattable: results
        .filter((result) => Boolean(fieldOf(result, 'unparsable')))
        .map((result) => textOf(fieldOf(result, 'path'))),
    };
  };
}

export function prettierFixStep(
  settings: PrettierSettings,
  files: readonly PrettierFile[],
  mergeBaseSha: string | undefined,
): FixStep {
  if (files.length === 0) {
    return { toolErrors: [], notes: [] };
  }
  const basePaths = new Map(files.map(({ path: name, basePath }) => [name, basePath ?? name]));
  try {
    const outcome = rewriteFormatted({
      projectRoot: settings.projectRoot,
      repositoryRoot: settings.repositoryRoot,
      mergeBaseSha,
      files,
      format: prettierFormatter(settings, 'prettier-fix', (name) => name),
      formatBase: prettierFormatter(settings, 'prettier-base-check', (name) =>
        String(basePaths.get(name)),
      ),
      keepLineEndings: false,
      tool: 'prettier',
      allFiles: settings.allFiles,
      writer: settings.writer,
    });
    return { toolErrors: [], notes: formatNotes('prettier', outcome) };
  } catch (error) {
    return { toolErrors: [fixerError('prettier-fix', error)], notes: [] };
  }
}
