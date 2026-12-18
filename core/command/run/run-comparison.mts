import { realpath } from 'node:fs/promises';
import path from 'node:path';
import { describeConfigOverrides } from '../../configuration/config.mts';
import { runGit } from '../../diff/git/repository/command.mts';
import { resolveComparison } from '../../diff/git/repository/git.mts';
import { clearDiffReports, outputRootFor } from '../../diff/reporting/reporters.mts';
import { runQualityDiff } from '../../diff/comparison/run-diff.mts';
import { comparisonPolicy } from '../../conventions/resolve.mts';
import { selectComparisonAnalyzers } from '../comparison/analyzers.mts';
import { fixIfRequested } from '../fix-request.mts';
import { runnerOptions } from '../comparison/runner-options.mts';
import { writeComparisonOutcome } from '../comparison/outcome.mts';
import { baseSetupResolver } from '../policy-review/base-setup.mts';
import { noticeDescriber } from '../policy-review/notices.mts';
import {
  type ComparisonCli,
  comparisonBaseOf,
  resolveRunCacheStore,
} from '../comparison/run-context.mts';
import { fieldOf, listOf } from '../../../shared/values/readers.mts';

export async function runComparisonCli(cli: ComparisonCli): Promise<unknown> {
  const { options, currentProjectRoot, config } = cli;
  const repositoryRoot = await realpath(
    runGit(currentProjectRoot, ['rev-parse', '--show-toplevel']).trim(),
  );
  const base = comparisonBaseOf(cli, repositoryRoot);
  const outputRoot = outputRootFor(currentProjectRoot, options.outputRoot, 'diff');
  const selection = selectComparisonAnalyzers(cli);
  const { analyzers } = selection;
  clearDiffReports(outputRoot);
  const headPolicy = comparisonPolicy({ ...cli, repositoryRoot, base }, resolveComparison);
  const fixResult = await fixIfRequested({ ...cli, headPolicy, outputRoot }, repositoryRoot, base);
  const cacheStore = resolveRunCacheStore(cli);
  const requestedBaseRef = base.baseRef;
  const report = await runQualityDiff({
    repositoryRoot,
    projectRelativePath: path.relative(repositoryRoot, currentProjectRoot) || '.',
    headProjectRoot: currentProjectRoot,
    requestedBaseRef,
    outputRoot,
    analyzers,
    ...selection.runFields,
    cacheStore,
    includeWorkingTree: true,
    captureHead: cli.captureHead,
    quick: cli.quick,
    staged: options.staged,
    additionalToolErrors: [...listOf(fieldOf(fixResult, 'toolErrors')), ...cli.setupErrors],
    configOverrides: describeConfigOverrides(config),
    headPolicy,
    resolveBaseSetup: baseSetupResolver(cli, config, headPolicy),
    describeNotices: noticeDescriber(config, headPolicy, currentProjectRoot),
    ...runnerOptions(cli),
  });
  return writeComparisonOutcome({ cli, report, base, outputRoot });
}
