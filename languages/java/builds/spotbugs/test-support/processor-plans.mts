import { mkdirSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import type { SpotbugsEnginePlan } from '../spotbugs-engine.mts';

export function lombokPlanOf(
  plan: SpotbugsEnginePlan,
  version: string | undefined,
  extra: object = {},
): SpotbugsEnginePlan {
  const lombok = path.join(plan.reportDir, 'lombok');
  const output = path.join(plan.reportDir, 'generated');
  mkdirSync(path.join(lombok, 'META-INF/services'), { recursive: true });
  mkdirSync(output, { recursive: true });
  writeFileSync(
    path.join(lombok, 'META-INF/services/javax.annotation.processing.Processor'),
    'lombok.launch.AnnotationProcessorHider$AnnotationProcessor\n',
  );
  if (version !== undefined) {
    writeFileSync(path.join(lombok, 'META-INF/MANIFEST.MF'), `Lombok-Version: ${version}\n`);
  }
  return {
    ...plan,
    processorPath: [lombok],
    runsProcessors: true,
    classes: ['/build/classes/java/main'],
    processorOutputs: [output],
    ...extra,
  };
}

export function processorPlanOf(plan: SpotbugsEnginePlan): SpotbugsEnginePlan {
  const processors = path.join(plan.reportDir, 'processors');
  const output = path.join(plan.reportDir, 'generated');
  mkdirSync(path.join(processors, 'META-INF/services'), { recursive: true });
  mkdirSync(output, { recursive: true });
  writeFileSync(
    path.join(processors, 'META-INF/services/javax.annotation.processing.Processor'),
    'com.example.Proc\n',
  );
  return {
    ...plan,
    processorPath: [processors],
    runsProcessors: true,
    classes: ['/build/classes/java/main'],
    processorOutputs: [output],
  };
}
