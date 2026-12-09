import path from 'node:path';
import {
  readEngineFindings,
  type EngineFinding,
} from '../../../../../../shared/engine/engine-rows.mts';
import { runEngineSync } from '../../../../../../shared/engine/engine-run.mts';
import { writeLines } from '../../../../../../shared/filesystem.mts';
import { CUSTOM_PREFIX } from '../../../../../../shared/custom-rules/findings.mts';
import type { RuleHeader } from '../../../../../../shared/custom-rules/rule-headers.mts';
import { withTypescript7Config } from '../../../typecheck/removed-options/typescript7-config.mts';

/** The engine's `typescript-lint` pass over the project's code files with its `typescript` and `javascript` rules. */
export type Pass = {
  readonly binary: string;
  readonly projectRoot: string;
  readonly directory: string;
  /** The rule files and folders, as absolute paths. */
  readonly ruleSources: readonly string[];
  readonly rules: readonly RuleHeader[];
  /** The TypeScript 7 compiler and the project's tsconfig, for the rules that ask for types. */
  readonly types?: { readonly compiler: string; readonly project: string };
};

function idsOf(rules: readonly RuleHeader[]): string {
  return rules.map(({ id }) => `${CUSTOM_PREFIX}${id}`).join(',');
}

function ruleArguments(ruleSources: readonly string[]): string[] {
  return ruleSources.flatMap((source) => ['--custom-rules', source]);
}

function failed(stderr: string): Error {
  return new Error(`nitpicker-engine failed on the custom rules: ${stderr.trim()}`);
}

/** The `typescript` and `javascript` rules on the project's code files, in the `typescript-lint` pass. */
export function typescriptRows(pass: Pass, listFiles: () => readonly string[]): EngineFinding[] {
  const files = pass.rules.length === 0 ? [] : listFiles();
  if (files.length === 0) {
    return [];
  }
  const list = path.join(pass.directory, 'files.tsv');
  const out = path.join(pass.directory, 'findings.json');
  writeLines(list, files, (file) => `${path.join(pass.projectRoot, file)}\t${file}`);
  function lint(types: readonly string[]) {
    return runEngineSync(
      ['typescript-lint', '--files', list, ...ruleArguments(pass.ruleSources)].concat([
        '--rules',
        idsOf(pass.rules),
        ...types,
        '--out',
        out,
      ]),
      { binary: pass.binary, cwd: pass.projectRoot },
    );
  }
  const { types } = pass;
  const run =
    types === undefined || !pass.rules.some((rule) => rule.types)
      ? lint([])
      : withTypescript7Config(types.project, (project) =>
          lint(['--compiler', types.compiler, '--project', project]),
        );
  if (run.status !== 0) {
    throw failed(run.stderr);
  }
  return readEngineFindings(out);
}
