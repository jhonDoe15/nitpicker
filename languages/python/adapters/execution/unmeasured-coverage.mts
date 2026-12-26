import { readFileSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { fieldOf, fieldsOf, parseJson, type Fields } from '../../../../shared/values/readers.mts';
import { isGeneratedPython } from '../../libraries/generated-files.mts';
import { listProductionFiles } from '../analysis/python-sources.mts';
import { writeUnmeasuredConfig } from '../configuration/coverage-config/python-coverage-config.mts';
import type { ToolContext } from '../typed/context/tool-context-types.mts';
import { run } from './processes/python-process.mts';
import type { SpawnResult } from './typed/process-types.mts';

const COVERAGE_FAILED = 'coverage-failed';
const NO_DATA_EXIT = 1;
const NO_DATA = /^No data to report\.?\s*$/mu;
const FILES_PER_CALL = 200;
const PART_REPORT = 'coverage-unmeasured.json';

type JsonRequest = {
  readonly config: string;
  readonly report: string;
  readonly files?: readonly string[];
  readonly noDataAccepted: boolean;
};

function hasNoData({ status, stdout, stderr }: SpawnResult): boolean {
  return status === NO_DATA_EXIT && NO_DATA.test(`${stdout}\n${stderr}`);
}

function runCoverageJson(
  context: ToolContext,
  { config, report, files = [], noDataAccepted }: JsonRequest,
): Fields {
  const options = ['--rcfile', config, '-o', report, '--fail-under=0', '--ignore-errors'];
  const named = files.length === 0 ? [] : ['--', ...files];
  const { status } = run(context, ['coverage', 'json', ...options, ...named], {
    accepted: (ended) => ended.status === 0 || (noDataAccepted && hasNoData(ended)),
    rule: COVERAGE_FAILED,
  });
  return status === 0 ? fieldsOf(parseJson(readFileSync(report, 'utf8'))) : {};
}

function filesOf(report: Fields): Fields {
  return fieldsOf(fieldOf(report, 'files'));
}

function unmeasuredFiles(
  { projectRoot }: ToolContext,
  sources: readonly string[],
  measured: Fields,
): string[] {
  const known = new Set(Object.keys(measured).map((file) => path.resolve(projectRoot, file)));
  return listProductionFiles(projectRoot, sources).filter(
    (file) => !(known.has(path.resolve(projectRoot, file)) || isGeneratedPython(projectRoot, file)),
  );
}

export function writeCoverageJson(
  context: ToolContext,
  {
    config,
    report,
    sources,
    testsPassed,
  }: {
    readonly config: string;
    readonly report: string;
    readonly sources: readonly string[];
    readonly testsPassed: boolean;
  },
): void {
  const measured = runCoverageJson(context, { config, report, noDataAccepted: testsPassed });
  const files = unmeasuredFiles(context, sources, filesOf(measured));
  const unmeasuredConfig = writeUnmeasuredConfig(context, sources);
  const part = path.join(context.reportRoot, PART_REPORT);
  const parts = Array.from({ length: Math.ceil(files.length / FILES_PER_CALL) }, (_, index) =>
    runCoverageJson(context, {
      config: unmeasuredConfig,
      report: part,
      files: files.slice(index * FILES_PER_CALL, (index + 1) * FILES_PER_CALL),
      noDataAccepted: true,
    }),
  );
  const tables = [measured, ...parts].flatMap((table) => Object.entries(filesOf(table)));
  writeFileSync(report, JSON.stringify({ ...measured, files: Object.fromEntries(tables) }));
}
