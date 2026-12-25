import { mkdirSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { insideFolder } from '../../../../shared/paths/contained-path.mts';
import type { SpotbugsEnginePlan } from '../spotbugs/spotbugs-engine.mts';
import {
  javaReportWith,
  type JavaRun,
} from '../../../../shared/engine/report/test-support/written-report.mts';
import type { EngineRun } from '../../../../shared/engine/engine-run.mts';

const REPORT_FOLDER = 'report';

export const SPOTBUGS_NOTICE = {
  step: 'spotbugs',
  tool: 'spotbugs',
  label: 'SpotBugs',
  unchecked: 'The SpotBugs patterns that run on the engine',
};

export type Started = { readonly argumentList: readonly string[]; readonly environment: unknown };

export function engineWriting(
  report: JavaRun,
  started: Started[] = [],
): (argumentList: readonly string[], options: { readonly environment: unknown }) => EngineRun {
  return (argumentList: readonly string[], options: { readonly environment: unknown }) => {
    started.push({ argumentList, environment: options.environment });
    writeFileSync(argumentList.at(-1) ?? '', JSON.stringify(javaReportWith(report)));
    return { status: 0, stdout: '', stderr: '' };
  };
}

export function engineSandbox(
  root: string,
  { withoutJmods }: { readonly withoutJmods?: true } = {},
): { readonly javaHome: string; readonly environment: { readonly NITPICKER_ENGINE: string } } {
  const binary = path.join(root, 'nitpicker-engine');
  writeFileSync(binary, '');
  const javaHome = path.join(root, 'jdk');
  mkdirSync(path.join(javaHome, withoutJmods === true ? 'bin' : 'jmods'), { recursive: true });
  return { javaHome, environment: { NITPICKER_ENGINE: binary } };
}

export function engineFolders(root: string): {
  readonly reportDir: string;
  readonly javaHome: string;
} {
  const reportDir = path.join(root, REPORT_FOLDER);
  const javaHome = path.join(root, 'jdk');
  mkdirSync(reportDir);
  mkdirSync(path.join(javaHome, 'jmods'), { recursive: true });
  return { reportDir, javaHome };
}

export function spotbugsPlanIn(root: string): SpotbugsEnginePlan {
  const { reportDir, javaHome } = engineFolders(root);
  return {
    reportDir,
    sources: [path.join(root, 'src/p/A.java')],
    classpath: [],
    processorPath: [],
    runsProcessors: false,
    analyzeGenerated: false,
    javaHome,
  };
}

export function staleReport(root: string, name: string): string {
  const report = insideFolder(path.join(root, REPORT_FOLDER), name, REPORT_FOLDER);
  mkdirSync(path.dirname(report), { recursive: true });
  writeFileSync(report, 'stale');
  return report;
}
