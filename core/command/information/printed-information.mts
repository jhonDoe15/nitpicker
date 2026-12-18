import { docsUrl } from '../../../shared/messages/docs-url.mts';
import { textOf } from '../../../shared/values/readers.mts';
import { packageVersion } from '../../help/package-version.mts';
import { type InformationCli, projectAnalyzers, projectPreset } from './project-analyzers.mts';
import { withLanguages } from '../../languages/language-table.mts';
import { usageText } from '../../help/usage-text.mts';
import type { CliOptions, ExitCode, TextOutput } from '../../cli-context.mts';

const USAGE_PAGE = 'docs/usage.md';

export function projectUsageText(cli: InformationCli = { options: {}, environment: {} }): string {
  return usageText({
    analyzers: projectAnalyzers(cli),
    referenceUrl: docsUrl(USAGE_PAGE),
  });
}

/** The exit code of a help or version request, or undefined for any other command line. */
export function printedInformation(
  options: CliOptions,
  cli: Omit<InformationCli, 'options'> & { readonly stdout: TextOutput },
): ExitCode | undefined {
  if (options.help) {
    return withLanguages([projectPreset({ ...cli, options })], () => {
      cli.stdout.write(projectUsageText({ ...cli, options }));
      return 0;
    });
  }
  if (options.version) {
    cli.stdout.write(`${textOf(packageVersion())}\n`);
    return 0;
  }
  return undefined;
}
