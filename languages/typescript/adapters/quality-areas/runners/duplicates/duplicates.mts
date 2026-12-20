import { spawnSync } from 'node:child_process';
import path from 'node:path';
import { jscpdBinary } from '../../../../../../core/tooling/native-binary/jscpd-binary.mts';
import { describeProcessEnd } from '../../../../../../shared/processes/process-failure.mts';
import { readFileSync, writeFileSync, realpathSync, unlinkSync } from 'node:fs';
import type { Finding } from '../../../static-checks/shared.mts';
import type { QualityAreaOptions } from '../../typed/area-types.mts';
import { fieldOf, fieldsOf, listOf } from '../../../../../../shared/values/readers.mts';
import { existingRoots } from '../../../typed/static-checks.mts';
import { readLayout } from '../../../typed/head-policy.mts';
import { trackTemporaryPath } from '../../../typed/tooling.mts';
import { jscpdConfigOf } from '../../../../preset/typed/tool-config/tool-config-guards.mts';
import { parseReportJson } from '../../typed/tooling.mts';
import {
  type JscpdConfig,
  type JscpdRun,
  type RenamedReport,
  layeredJscpdConfig,
  layoutJscpdConfig,
  normalizeDuplicates,
  renamedDuplicatesReport,
  rootsPattern,
} from '../../typed/repository.mts';

const MAX_OUTPUT_BYTES = 50 * 1024 * 1024;
const JSCPD_TIMEOUT_MS = 10 * 60 * 1000;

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
  return function runJscpd({ configPath, cwd = options.projectRoot }): unknown {
    const result = spawnSync(jscpdBinary(), ['--config', configPath], {
      cwd,
      encoding: 'utf8',
      maxBuffer: MAX_OUTPUT_BYTES,
      timeout: JSCPD_TIMEOUT_MS,
    });
    if (result.error !== undefined) {
      throw result.error;
    }
    if (result.status !== 0) {
      throw new Error(describeProcessEnd(options.kind, result));
    }
    return result;
  };
}

function duplicatesNormalizeOptions(
  options: QualityAreaOptions,
  renamed: RenamedReport | undefined,
): Parameters<typeof normalizeDuplicates>[2] {
  return {
    configuredPaths: [],
    projectRoot: options.projectRoot,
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
    path: ['.'],
    pattern: rootsPattern(config.path),
    absolute: false,
    reporters: ['json'],
    output: outputDirectory,
  };
  writeFileSync(configPath, `${JSON.stringify(settings)}\n`);
  try {
    runJscpd({ configPath: configName });
    const report: unknown = JSON.parse(
      readFileSync(path.join(outputDirectory, 'jscpd-report.json'), 'utf8'),
    );
    const renamed = renamedDuplicatesReport({
      projectRoot: options.projectRoot,
      config,
      runJscpd,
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
  return normalizeDuplicates(
    withProjectRelativeNames(report, realpathSync(options.projectRoot)),
    options.analyzerName,
    duplicatesNormalizeOptions(options, renamed),
  );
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
