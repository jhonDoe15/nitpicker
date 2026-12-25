import { cpSync, readFileSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import type * as ReuseAhead from '../../../builds/reuse-ahead/reuse-ahead.mts';
import { partOf } from '../../../builds/reuse-ahead/reuse-request.mts';
import {
  fieldOf,
  fieldsOf,
  parseJson,
  textOf,
  textsOf,
} from '../../../../../shared/values/readers.mts';
import { writeFiles } from '../../../../../core/diff/git/test-support/fixture-files.mts';
import {
  projectWithReports,
  removeTemporaryReportProjects,
} from '../../reporting/__tests__/java-report-project.mts';
import { reportBaseOf, rootReports } from '../../test-support/report-base.mts';
import { buildFindings } from '../build-findings.mts';
import { startParts } from './started-parts.mts';

const ahead = vi.hoisted(() => ({ startReuseAhead: vi.fn<(request: string) => void>() }));

vi.mock('../../../builds/reuse-ahead/reuse-ahead.mts', async (importOriginal) => ({
  ...(await importOriginal<typeof ReuseAhead>()),
  startReuseAhead: ahead.startReuseAhead,
}));

const SOURCES = 'src/main/java/demo';
const REPORT_PREFIX = '-Pnitpicker.reportDir=';

function startedParts(): string[] {
  return ahead.startReuseAhead.mock.calls.map(([request]) => partOf(request)).toSorted();
}

function largeProject(): string {
  const root = projectWithReports();
  writeFiles(
    root,
    Object.fromEntries(
      Array.from({ length: 50 }, (_, at) => [`${SOURCES}/A${String(at)}.java`, 'package demo;\n']),
    ),
  );
  const manifest = path.join(rootReports(root), 'manifest.json');
  const written = fieldsOf(parseJson(readFileSync(manifest, 'utf8')));
  writeFileSync(manifest, JSON.stringify({ ...written, spring: true }));
  return root;
}

function reportDirFrom(options: unknown): string {
  const args = textsOf(fieldOf(parseJson(textOf(fieldOf(options, 'input'))), 'args'));
  return String(args.find((entry) => entry.startsWith(REPORT_PREFIX))).slice(REPORT_PREFIX.length);
}

beforeEach(() => {
  ahead.startReuseAhead.mockClear();
});

afterEach(() => {
  removeTemporaryReportProjects();
});

describe('the parts of the report that run side by side after the build', () => {
  it('start with the Gradle report', () => {
    const root = largeProject();
    writeFileSync(path.join(root, 'settings.gradle'), '');

    buildFindings(root, {
      gradle: 'gradle',
      spawn: (_command, _args, options) => {
        cpSync(reportBaseOf(root), reportDirFrom(options), { recursive: true });
        const stdout = JSON.stringify({ stdout: '', stderr: '', status: 0 });
        return { pid: 1, output: [], stdout, stderr: '', status: 0, signal: null };
      },
    });

    expect(startedParts()).toEqual(['class-uses', 'duplicates', 'reuse', 'review', 'spring']);
  });

  it('start with the Maven report', () => {
    const root = largeProject();
    const manifest = readFileSync(path.join(rootReports(root), 'manifest.json'), 'utf8');
    writeFiles(root, { 'pom.xml': '<project/>\n', 'target/nitpicker/manifest.json': manifest });

    buildFindings(
      root,
      {},
      {
        runMavenPreset: () => ({
          moduleDirs: [root],
          failedModules: [],
          complete: true,
          formatAdvice: undefined,
          testsFailures: [],
          notAffected: [],
          unseenModules: false,
          buildIndexReport: 'absent.json',
        }),
        startParts,
        readModuleReport: () => ({ findings: [], imports: undefined }),
      },
    );

    expect(startedParts()).toEqual(['class-uses', 'duplicates', 'maven-design', 'review']);
  });
});
