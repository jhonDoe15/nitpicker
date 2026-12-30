import { spawnJscpd } from '../../../../../../core/tooling/native-binary/spawn-jscpd.mts';
import path from 'node:path';
import { jscpdBinary } from '../../../../../../core/tooling/native-binary/jscpd-binary.mts';
import { readFileSync, writeFileSync, realpathSync, unlinkSync } from 'node:fs';
import type { Finding } from '../../../static-checks/shared.mts';
import type { QualityAreaOptions } from '../../typed/area-types.mts';
import { fieldOf, fieldsOf, listOf, textOf } from '../../../../../../shared/values/readers.mts';
import { jscpdIgnoreGlobs } from '../../../../preset/layout/source-root/root-paths.mts';
import { jscpdConfigOf } from '../../../../preset/typed/tool-config/tool-config-guards.mts';
import { parseReportJson } from '../../typed/tooling.mts';
import {
  type JscpdConfig,
  type JscpdRun,
  type RenamedReport,
  layeredJscpdConfig,
  layoutJscpdConfig,
} from '../../typed/repository.mts';
import { existingRoots } from '../../../../preset/layout.mts';
import { readLayout } from '../../../../preset/head-policy.mts';
import { trackTemporaryPath } from '../../../../../../core/tooling/temporary-files.mts';
import { normalizeDuplicates } from '../../../../preset/duplicates/normalize.mts';
import { renamedDuplicatesReport } from '../../../../preset/duplicates/renamed.mts';
import { rootsPattern } from '../../../../../../core/tooling/jscpd/skipped-folders.mts';

import { requireSourcesRead } from './read-nothing.mts';
import { jsonFile } from '../../../../../../shared/values/json/json-file.mts';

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

function jscpdRunner(options: QualityAreaOptions): JscpdRun {
  return function runJscpd({ configPath, cwd = options.projectRoot }): void {
    spawnJscpd({
      binary: jscpdBinary(options.environment),
      args: ['--config', configPath],
      cwd,
      name: options.kind,
    });
  };
}

function duplicatesNormalizeOptions(
  options: QualityAreaOptions,
  renamed: RenamedReport | undefined,
): Parameters<typeof normalizeDuplicates>[2] {
  return {
    configuredPaths: [],
    projectRoot: options.projectRoot,
    environment: options.environment,
    renamedReport:
      renamed === undefined ? undefined : withProjectRelativeNames(renamed.report, renamed.root),
  };
}

function runDuplicatesReport(
  options: QualityAreaOptions,
  config: JscpdConfig,
  outputDirectory: string,
): { readonly report: unknown; readonly renamed: RenamedReport | undefined } {
  const runJscpd = jscpdRunner(options);
  const configName = '.nitpicker-diff-jscpd.json';
  const configPath = path.join(options.projectRoot, configName);
  trackTemporaryPath(configPath);
  const settings = {
    ...config,
    ignore: jscpdIgnoreGlobs(config.path, listOf(config['ignore']).map(textOf)),
    path: ['.'],
    pattern: rootsPattern(config.path),
    absolute: false,
    reporters: ['json'],
    output: outputDirectory,
  };
  function scan(limits: object): unknown {
    writeFileSync(configPath, `${JSON.stringify({ ...settings, ...limits })}\n`);
    runJscpd({ configPath: configName });
    return jsonFile(path.join(outputDirectory, 'jscpd-report.json'));
  }
  try {
    const report = scan({});
    requireSourcesRead({ projectRoot: options.projectRoot, config, report, scanEveryFile: scan });
    const renamed = renamedDuplicatesReport({
      projectRoot: options.projectRoot,
      config,
      runJscpd,
      environment: options.environment,
    });
    return { report, renamed };
  } finally {
    unlinkSync(configPath);
  }
}

export function runDuplicates(options: QualityAreaOptions): Finding[] {
  const config = duplicatesJscpdConfig(options);
  if (config.path.length === 0) {
    return [];
  }
  const outputDirectory = path.join(options.projectRoot, 'reports/quality/duplicates');
  const { report, renamed } = runDuplicatesReport(options, config, outputDirectory);
  const findings = normalizeDuplicates(
    withProjectRelativeNames(report, realpathSync(options.projectRoot)),
    options.analyzerName,
    duplicatesNormalizeOptions(options, renamed),
  );
  return [...findings, ...unparsedNotes(renamed, options.analyzerName)];
}

function unparsedNotes(renamed: RenamedReport | undefined, analyzerName: string): Finding[] {
  return (renamed?.unparsed ?? []).map(({ file, reason }) => ({
    tool: analyzerName,
    rule: 'unparsed-file',
    path: file,
    identity: 'unparsed-file',
    message: `${analyzerName} could not parse ${file} (${reason}), so it searched it only for copies with the same names.`,
    classification: 'descriptive',
  }));
}

function projectRelativeSide(side: unknown, projectRoot: string): unknown {
  const name = fieldOf(side, 'name');
  return typeof name === 'string' && path.isAbsolute(name)
    ? { ...fieldsOf(side), name: path.relative(projectRoot, name) }
    : side;
}

function withProjectRelativeNames(report: unknown, projectRoot: string): unknown {
  return {
    ...fieldsOf(report),
    duplicates: listOf(fieldOf(report, 'duplicates')).map((duplicate) => ({
      ...fieldsOf(duplicate),
      firstFile: projectRelativeSide(fieldOf(duplicate, 'firstFile'), projectRoot),
      secondFile: projectRelativeSide(fieldOf(duplicate, 'secondFile'), projectRoot),
    })),
  };
}
