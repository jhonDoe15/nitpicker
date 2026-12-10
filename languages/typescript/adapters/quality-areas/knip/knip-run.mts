import { mkdtempSync, readFileSync, rmSync, statSync, unlinkSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { checkoutModuleUrl } from '../../../../../shared/paths/checkout-module.mts';
import { parseJson } from '../../../../../shared/values/readers.mts';
import { toolBinaryPath, trackTemporaryPath, untrackTemporaryPath } from '../../typed/tooling.mts';
import {
  hasEncodedRegExp as untypedHasEncodedRegExp,
  revivedExpression as untypedRevivedExpression,
} from '../../../preset/project-tools/config-values.mts';
import { projectToolLayer as untypedProjectToolLayer } from '../../../preset/project-tools/project-tool-policy.mts';
import { KNIP_TOOL } from '../../../preset/project-tools/project-config-files.mts';
import type { QualityAreaOptions } from '../typed/area-types.mts';
import type { KnipConfig } from '../typed/policy.mts';
import type { KnipReport } from '../../../preset/unused-api/test-only/typed/knip-types.mts';
import type { ToolSettings } from '../../../preset/typed/head-policy-types.mts';
import { readHeadPolicy } from '../../typed/head-policy.mts';
import { runNodeTool } from '../typed/tooling.mts';
import {
  type KnipLayer,
  layeredKnipConfig,
  withoutTemporaryFiles,
  writtenKnipConfig,
} from './knip-layers.mts';
import { KNIP_JSON_REPORTER_VARIABLE, KNIP_REPORT_FILE_VARIABLE } from './knip-reporter.mts';

const hasEncodedRegExp: (value: KnipConfig) => boolean = untypedHasEncodedRegExp;
const revivedExpression: (value: KnipConfig) => string = untypedRevivedExpression;
const projectToolLayer: (
  tool: string,
  settings: ToolSettings | undefined,
) => KnipLayer | undefined = untypedProjectToolLayer;

const MANIFEST_GUARD = checkoutModuleUrl(new URL('manifest-guard.mjs', import.meta.url)).href;
const FILE_REPORTER = fileURLToPath(
  checkoutModuleUrl(new URL('knip-reporter.mjs', import.meta.url)),
);

function manifestGuard(manifestPath: string): string {
  const source = [
    `import { guardKnipManifest } from ${JSON.stringify(MANIFEST_GUARD)};`,
    `guardKnipManifest(${JSON.stringify(manifestPath)});`,
  ].join('\n');
  return `data:text/javascript,${encodeURIComponent(source)}`;
}
function isKnipReport(value: unknown): value is KnipReport {
  return typeof value === 'object' && value !== null;
}

function readKnipReport(reportFile: string, logged: string): KnipReport {
  if (statSync(reportFile, { throwIfNoEntry: false })?.isFile() !== true) {
    const output = logged.trim();
    throw new Error(`knip wrote no report${output.length === 0 ? '' : `; it printed: ${output}`}`);
  }
  const report = parseJson(readFileSync(reportFile, 'utf8'));
  if (!isKnipReport(report)) {
    throw new TypeError('knip did not report a JSON object');
  }
  return report;
}

function jsonReporterPath(options: QualityAreaOptions): string {
  const bin = toolBinaryPath('knip', { projectRoot: options.liveProjectRoot, bin: 'bin/knip.js' });
  return path.join(path.dirname(bin), '..', 'dist', 'reporters', 'json.js');
}

const CONFIG_BASENAME = '.nitpicker-diff-knip';

export function withProjectKnipConfig(config: KnipConfig): KnipConfig {
  return layeredKnipConfig(config, projectToolLayer(KNIP_TOOL, readHeadPolicy().tools['knip']));
}

export function knipConfigFile(
  projectRoot: string,
  config: KnipConfig,
): { path: string; text: string } {
  const written = withoutTemporaryFiles(writtenKnipConfig(config));
  return hasEncodedRegExp(written)
    ? {
        path: path.join(projectRoot, `${CONFIG_BASENAME}.mjs`),
        text: `export default ${revivedExpression(written)};\n`,
      }
    : {
        path: path.join(projectRoot, `${CONFIG_BASENAME}.json`),
        text: `${JSON.stringify(written, null, 2)}\n`,
      };
}

type RunKnip = (request: Parameters<typeof runNodeTool>[0]) => { readonly stdout: string };

export function knipReport(
  options: QualityAreaOptions,
  config: KnipConfig,
  run: RunKnip = runNodeTool,
): KnipReport {
  const file = knipConfigFile(options.projectRoot, config);
  trackTemporaryPath(file.path);
  writeFileSync(file.path, file.text);
  const reportRoot = mkdtempSync(path.join(tmpdir(), 'nitpicker-knip-report-'));
  trackTemporaryPath(reportRoot);
  const reportFile = path.join(reportRoot, 'report.json');
  try {
    const result = run({
      options,
      relativeToolPath: 'knip/bin/knip.js',
      nodeArguments: ['--import', manifestGuard(path.join(options.projectRoot, 'package.json'))],
      arguments_: ['--config', file.path, '--reporter', FILE_REPORTER],
      environment: {
        [KNIP_JSON_REPORTER_VARIABLE]: jsonReporterPath(options),
        [KNIP_REPORT_FILE_VARIABLE]: reportFile,
      },
      acceptedStatuses: [0, 1],
    });
    return readKnipReport(reportFile, result.stdout);
  } finally {
    unlinkSync(file.path);
    rmSync(reportRoot, { recursive: true, force: true });
    untrackTemporaryPath(reportRoot);
  }
}
