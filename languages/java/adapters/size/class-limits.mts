import { existsSync } from 'node:fs';
import path from 'node:path';
import { classLimitFindings } from '../../../../shared/rules/size/class-limits.mts';
import { inModule } from '../../builds/paths/module-path.mts';
import { forwarderCounts } from './forwarders/forwarder-counts.mts';
import { inheritanceDepths } from './inheritance.mts';
import { callUntyped } from '../typed/java-values.mts';
import { fieldOf, fieldsOf, listOf } from '../../../../shared/values/readers.mts';
import { readJsonFile } from '../../../../shared/filesystem.mts';

const CLASSES_REPORT = 'classes.json';

export function readClassLimitFindings(reportRoot: string, limits: unknown): unknown {
  const report = path.join(reportRoot, CLASSES_REPORT);
  if (!existsSync(report)) {
    throw new Error(
      `The ${CLASSES_REPORT} report is missing from ${reportRoot}: the structure step (StructureMetrics.java) did not write it, so the class limits cannot be checked`,
    );
  }
  const parsed: unknown = readJsonFile(report);
  const depths = callUntyped(inheritanceDepths, parsed);
  const ownMethods = forwarderCounts();
  const classes = listOf(fieldOf(parsed, 'classes')).map((entry) => {
    const inheritanceDepth: unknown = Reflect.apply(Reflect.get(Map.prototype, 'get'), depths, [
      entry,
    ]);
    const methods = ownMethods(entry, fieldOf(limits, 'projectRoot'));
    return { ...fieldsOf(entry), inheritanceDepth, ...methods };
  });
  return callUntyped(classLimitFindings, classes, {
    analyzerName: 'structure',
    thresholds: fieldOf(limits, 'thresholds'),
    exceptions: fieldOf(limits, 'exceptions'),
    projectPath: (file: unknown) => callUntyped(inModule, fieldOf(limits, 'modulePath'), file),
  });
}
