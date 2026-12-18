import path from 'node:path';
import { readFileSync, writeFileSync } from 'node:fs';
import {
  argumentSetOf,
  levelArguments,
  ownClasses,
} from '../../languages/java/builds/errorprone/engine-arguments.mts';
import { writeInputs } from '../../languages/java/builds/errorprone/engine-inputs.mts';
import { findEngine } from '../../shared/engine/engine-binary.mts';
import { runEngineSync } from '../../shared/engine/engine-run.mts';
import { TOOL_RUN_CEILING_MS } from '../../shared/processes/deadlines.mts';
import { callAuditIn, succeeded, type SetSteps } from './skip-compare-steps.mts';

type Environment = Readonly<Record<string, string | undefined>>;

export function auditStep(
  javaHome: string,
  environment: Environment,
  run: typeof runEngineSync = runEngineSync,
): SetSteps['audit'] {
  const binary = findEngine(environment);
  return (folder, original) => {
    const { head, sources } = argumentSetOf(readFileSync(original, 'utf8'));
    const own = ownClasses(head);
    if (binary === undefined || own.length === 0 || sources.length === 0) {
      return undefined;
    }
    const base = path.join(folder, 'audit');
    const { listed, lookup, modules, modulePath } = writeInputs(base, head, sources);
    const classes = `${base}.own-classes.txt`;
    writeFileSync(classes, own.join('\n'));
    const report = `${base}.json`;
    const args = [
      ...['--files', listed, '--classpath', lookup],
      ...(modulePath.length === 0 ? [] : ['--module-path', modules]),
      ...levelArguments(head),
      ...['--jdk', javaHome, '--audit-calls', classes, '--out', report],
    ];
    succeeded(
      run(args, { binary, environment, timeoutMs: TOOL_RUN_CEILING_MS }),
      `call audit of ${original}`,
    );
    return callAuditIn(report);
  };
}
