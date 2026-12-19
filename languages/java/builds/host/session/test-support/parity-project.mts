import { cpSync, mkdirSync, rmSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { collectJavaFindings } from '../../../../adapters/java-diff.mts';
import { reportsUnder } from './report-parity.mts';

export type ParityModules = readonly (readonly [string, string])[];
export type ParityRun = { readonly reports: Record<string, string>; readonly findings: unknown };
type ParityAnalysis = { readonly gradle: string; readonly preset: string };

const FIXTURES = path.resolve(import.meta.dirname, '../../../../adapters/fixtures');
const DUPLICATE_REPORTS =
  /(?:^|\/)(?:jscpd(?:-renamed)?\/|(?:renamed-)?(?:kotlin-)?duplicates\.json$)/u;

export function fixtureProject(source: string, root: string): string {
  cpSync(path.join(FIXTURES, source), root, { recursive: true });
  return root;
}

export function gradleModulesProject(root: string, name: string, modules: ParityModules): string {
  mkdirSync(root);
  writeFileSync(
    path.join(root, 'settings.gradle'),
    `rootProject.name = '${name}'\n${modules.map(([, module]) => `include '${module}'\n`).join('')}`,
  );
  for (const [sources, module] of modules) {
    cpSync(path.join(FIXTURES, sources), path.join(root, module), { recursive: true });
    rmSync(path.join(root, module, 'settings.gradle'), { force: true });
  }
  return root;
}

export function analyzedRun(root: string, { gradle, preset }: ParityAnalysis): ParityRun {
  const reportDirectory = path.join(root, 'reports');
  try {
    const findings = collectJavaFindings(root, {
      gradle,
      policy: { quick: true, preset },
      reportDirectory,
    });
    const reports = Object.fromEntries(
      Object.entries(reportsUnder(reportDirectory, root)).filter(
        ([name]) => !DUPLICATE_REPORTS.test(name),
      ),
    );
    return { reports, findings };
  } finally {
    rmSync(reportDirectory, { recursive: true, force: true });
  }
}
