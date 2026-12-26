import { existsSync } from 'node:fs';
import path from 'node:path';
import type { ModuleLimits } from '../reporting/typed/module-context.mts';
import {
  classLimitFindings,
  type ClassFinding,
} from '../../../../shared/rules/size/class-limits.mts';
import { readJsonFile } from '../../../../shared/filesystem.mts';
import { fieldOf } from '../../../../shared/values/readers.mts';
import { inModule } from '../../builds/paths/module-path.mts';
import { forwarderCounts } from './forwarders/forwarder-counts.mts';
import { inheritanceDepths, type ClassReport } from './inheritance.mts';

const CLASSES_REPORT = 'classes.json';

function isClassReport(value: unknown): value is ClassReport {
  return Array.isArray(fieldOf(value, 'classes'));
}

function readClasses(file: string): ClassReport {
  const report = readJsonFile(file);
  if (!isClassReport(report)) {
    throw new TypeError(`${file} lists no classes, so the class limits cannot be checked`);
  }
  return report;
}

export function readClassLimitFindings(
  reportRoot: string,
  limits: ModuleLimits & { readonly projectRoot: string },
): ClassFinding[] {
  const report = path.join(reportRoot, CLASSES_REPORT);
  if (!existsSync(report)) {
    throw new Error(
      `The ${CLASSES_REPORT} report is missing from ${reportRoot}: the structure step (StructureMetrics.java) did not write it, so the class limits cannot be checked`,
    );
  }
  const parsed = readClasses(report);
  const depths = inheritanceDepths(parsed);
  const ownMethods = forwarderCounts();
  const classes = parsed.classes.map((entry) => {
    const methods = ownMethods(entry, limits.projectRoot);
    return { ...entry, inheritanceDepth: depths.get(entry), ...methods };
  });
  return classLimitFindings(classes, {
    analyzerName: 'structure',
    thresholds: limits.thresholds,
    exceptions: limits.exceptions,
    projectPath: (file) => inModule(limits.modulePath, file),
  });
}
