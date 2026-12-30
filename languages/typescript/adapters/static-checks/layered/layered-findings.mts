import { readFile } from 'node:fs/promises';
import type * as Prettier from 'prettier';
import type { Environment } from '../../../../../shared/processes/environment.mts';
import { insideFolder } from '../../../../../shared/paths/contained-path.mts';
import { prettierPrecedence, readLayout } from '../../../preset/head-policy.mts';
import type { StaticCheckOptions } from '../arguments.mts';
import type { Finding } from '../shared.mts';
import { isIgnoredByLayers, layeredPrettierOptions } from '../../typed/checks/prettier-layers.mts';
import { settledFiles } from '../../prettier/prefilter/unsettled-files.mts';
import { formattedOrUnparsed } from '../../prettier/unparsed/unparsed-files.mts';
import { checkedFindings, configNotLoaded } from '../../prettier/formatting-findings.mts';

type LayeredRequest = {
  readonly options: StaticCheckOptions & { readonly environment: Environment };
  readonly prettier: typeof Prettier;
  readonly policyOptions: Prettier.Options;
  readonly policyIgnorePath: string;
};

type LayeredFile = { readonly file: string; readonly layered: Prettier.Options };

export async function layeredFormattingFindings(
  files: readonly string[],
  { options, prettier, policyOptions, policyIgnorePath }: LayeredRequest,
): Promise<Finding[]> {
  const layout = readLayout();
  const candidates = files.filter((relativePath) => !layout.isExcluded(relativePath));
  const layers = {
    precedence: prettierPrecedence(),
    policyIgnorePath,
    projectRoot: options.projectRoot,
    liveProjectRoot: options.liveProjectRoot,
  };
  const configErrors: unknown[] = [];
  function onConfigError(error: unknown): void {
    configErrors.push(error);
  }
  const optioned = await Promise.all(
    candidates.map(async (relativePath) => {
      if (await isIgnoredByLayers(prettier, { ...layers, relativePath, onConfigError })) {
        return [];
      }
      const layered = await layeredPrettierOptions(prettier, {
        ...layers,
        policyOptions,
        relativePath,
        onConfigError,
      });
      return [{ file: relativePath, layered }];
    }),
  );
  const findings = await findingsOf(prettier, options, optioned.flat());
  return [...configNotLoaded(options.analyzerName, configErrors), ...findings];
}

async function findingsOf(
  prettier: typeof Prettier,
  options: LayeredRequest['options'],
  files: readonly LayeredFile[],
): Promise<Finding[]> {
  const settled = settledFiles({
    ...options,
    files: files.map(({ file, layered }) => ({ file, prettierConfig: JSON.stringify(layered) })),
  });
  const perFile = await Promise.all(
    files
      .filter(({ file }) => settled?.has(file) !== true)
      .map(async ({ file: relativePath, layered }) => {
        const filepath = insideFolder(options.projectRoot, relativePath, 'Prettier source');
        const source = await readFile(filepath, 'utf8');
        const result = await formattedOrUnparsed(() =>
          prettier.format(source, { ...layered, filepath }),
        );
        return checkedFindings({ tool: options.analyzerName, relativePath, source }, result);
      }),
  );
  return perFile.flat();
}
