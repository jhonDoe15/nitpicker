import { readFileSync } from 'node:fs';
import path from 'node:path';
import { renamedJscpdSettings } from '../../../../../../core/tooling/jscpd/config.mts';
import { rootsPattern } from '../../../../../../core/tooling/jscpd/skipped-folders.mts';
import { tokenCopies } from '../../../../../../core/tooling/jscpd/token-copies/token-copies.mts';
import { RENAMED_SETTINGS } from '../../../../../../shared/renamed-clones/tree.mts';
import { fieldOf, listOf, textOf } from '../../../../../../shared/values/readers.mts';
import { normalizeDuplicates } from '../../../../preset/duplicates/normalize.mts';
import { renamedSearchFiles } from '../../../../preset/duplicates/renamed.mts';
import { readLayout } from '../../../../preset/head-policy.mts';
import { existingRoots } from '../../../../preset/layout.mts';
import { jscpdIgnoreGlobs } from '../../../../preset/layout/source-root/root-paths.mts';
import { jscpdConfigOf } from '../../../../preset/typed/tool-config/tool-config-guards.mts';
import type { Finding } from '../../../static-checks/shared.mts';
import type { QualityAreaOptions } from '../../typed/area-types.mts';
import {
  type JscpdConfig,
  type RenamedReport,
  layeredJscpdConfig,
  layoutJscpdConfig,
} from '../../typed/repository.mts';
import { parseReportJson } from '../../typed/tooling.mts';
import { requireSourcesRead } from './read-nothing.mts';

function duplicatesJscpdConfig(options: QualityAreaOptions): JscpdConfig {
  const config = layoutJscpdConfig(
    jscpdConfigOf(
      parseReportJson(
        readFileSync(
          path.join(options.policyRoot, 'languages/typescript/preset/defaults/jscpd.json'),
          'utf8',
        ),
      ),
    ),
    readLayout(),
  );
  const layered = layeredJscpdConfig(config, options.environment);
  return { ...layered, path: existingRoots(options.projectRoot, config.path) };
}

type Scan = { readonly report: unknown; readonly renamed: RenamedReport };

function scanned(options: QualityAreaOptions, config: JscpdConfig): Scan | undefined {
  const { projectRoot, environment } = options;
  const settings = {
    ...config,
    project: path.resolve(projectRoot),
    ignore: jscpdIgnoreGlobs(config.path, listOf(config['ignore']).map(textOf)),
    path: ['.'],
    pattern: rootsPattern(config.path),
  };
  const { minTokens, minLines } = renamedJscpdSettings(config, RENAMED_SETTINGS);
  const files = renamedSearchFiles(projectRoot, config.path);
  const [report] =
    tokenCopies([{ ...settings, renamed: { files, minTokens, minLines } }], environment) ?? [];
  if (report === undefined) {
    return undefined;
  }
  requireSourcesRead({
    projectRoot,
    config,
    report,
    scanEveryFile: (limits) => tokenCopies([{ ...settings, ...limits }], environment)?.[0],
  });
  return { report, renamed: renamedReportOf(fieldOf(report, 'renamed')) };
}

function renamedReportOf(answer: unknown): RenamedReport {
  const unparsed = listOf(fieldOf(answer, 'unparsed')).map((entry) => ({
    file: textOf(fieldOf(entry, 'file')),
    reason: textOf(fieldOf(entry, 'reason')),
  }));
  return { report: answer, unparsed };
}

export function runDuplicates(options: QualityAreaOptions): Finding[] {
  const config = duplicatesJscpdConfig(options);
  const scan = config.path.length === 0 ? undefined : scanned(options, config);
  if (scan === undefined) {
    return [];
  }
  const findings = normalizeDuplicates(scan.report, options.analyzerName, {
    configuredPaths: [],
    projectRoot: options.projectRoot,
    environment: options.environment,
    renamedReport: scan.renamed.report,
  });
  return [...findings, ...unparsedNotes(scan.renamed, options.analyzerName)];
}

function unparsedNotes({ unparsed }: RenamedReport, analyzerName: string): Finding[] {
  return unparsed.map(({ file, reason }) => ({
    tool: analyzerName,
    rule: 'unparsed-file',
    path: file,
    identity: 'unparsed-file',
    message: `${analyzerName} could not parse ${file} (${reason}), so it searched it only for copies with the same names.`,
    classification: 'descriptive',
  }));
}
