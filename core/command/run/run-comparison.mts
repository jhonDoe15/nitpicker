import { realpath } from 'node:fs/promises';
import path from 'node:path';
import { describeConfigOverrides } from '../../configuration/config.mts';
import { runGit } from '../../diff/git/repository/command.mts';
import { resolveComparison } from '../../diff/git/repository/git.mts';
import { clearDiffReports, outputRootFor } from '../../diff/reporting/reporters.mts';
import { runQualityDiff } from '../../diff/comparison/run-diff.mts';
import { comparisonPolicy } from '../../conventions/resolve.mts';
import { once } from '../../../shared/values/caching/memoized.mts';
import { selectComparisonAnalyzers } from '../comparison/analyzers.mts';
import { fixIfRequested } from '../fix-request.mts';
import { headAfterFixes } from '../fix/fixed-head.mts';
import { runnerOptions } from '../comparison/runner-options.mts';
import { writeComparisonOutcome } from '../comparison/outcome.mts';
import { baseSetupResolver } from '../policy-review/base-setup.mts';
import { noticeDescriber } from '../policy-review/notices.mts';
import {
  type ComparisonCli,
  comparisonBaseOf,
  resolveRunCacheStore,
} from '../comparison/run-context.mts';

export async function runComparisonCli(cli: ComparisonCli): Promise<unknown> {
  const { options, currentProjectRoot, config } = cli;
  const repositoryRoot =
    cli.sharedHeadWorktree?.repositoryRoot ??
    (await realpath(runGit(currentProjectRoot, ['rev-parse', '--show-toplevel']).trim()));
  const base = comparisonBaseOf(cli, repositoryRoot);
  const compared = once(
    () => cli.sharedComparison ?? resolveComparison(repositoryRoot, base.baseRef),
  );
  const outputRoot = outputRootFor(currentProjectRoot, options.outputRoot, 'diff');
  const selection = selectComparisonAnalyzers(cli);
  const { analyzers } = selection;
  clearDiffReports(outputRoot);
  const headPolicy = comparisonPolicy(
    {
      ...cli,
      repositoryRoot,
      listing: cli.sharedComparison === undefined ? 'project' : 'repository',
    },
    compared,
  );
  const fixResult = await fixIfRequested({ ...cli, headPolicy, outputRoot }, repositoryRoot, base);
  const cacheStore = resolveRunCacheStore(cli);
  const requestedBaseRef = base.baseRef;
  const report = await runQualityDiff({
    repositoryRoot,
    projectRelativePath: path.relative(repositoryRoot, currentProjectRoot) || '.',
    headProjectRoot: currentProjectRoot,
    requestedBaseRef,
    resolvedComparison: compared(),
    outputRoot,
    analyzers,
    ...selection.runFields,
    cacheStore,
    includeWorkingTree: true,
    quick: cli.quick,
    staged: options.staged,
    additionalToolErrors: [...fixResult.toolErrors, ...cli.setupErrors],
    configOverrides: describeConfigOverrides(config),
    headPolicy,
    resolveBaseSetup: baseSetupResolver(cli, config, headPolicy),
    describeNotices: noticeDescriber(config, headPolicy, currentProjectRoot),
    ...runnerOptions(cli),
    ...headAfterFixes(cli, fixResult),
  });
  return writeComparisonOutcome({ cli, report, base, outputRoot });
}
