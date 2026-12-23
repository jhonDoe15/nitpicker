import { existsSync } from 'node:fs';
import { spawnSync } from 'node:child_process';
import path from 'node:path';
import { checked, ok, startedTool } from '../../../core/doctor/doctor-checks.mts';
import type { DoctorCheck, DoctorProject } from '../../../core/doctor/doctor-types.mts';
import { optionalText, fieldOf } from '../../../shared/values/readers.mts';
import { detectJavaBuild } from '../catalog/java-build.mts';
import { projectJava } from '../maven/jdk/jdk-probe.mts';

const MINIMUM_JDK = 17;

const BUILD_TOOLS = {
  maven: { wrapper: 'mvnw', tool: 'mvn', variable: 'NITPICKER_MAVEN' },
  gradle: { wrapper: 'gradlew', tool: 'gradle', variable: 'NITPICKER_GRADLE' },
} as const;

function jdkCheck(): DoctorCheck {
  return checked('JDK', 'JAVA_HOME', () => {
    const { java, feature } = projectJava(spawnSync);
    return feature >= MINIMUM_JDK
      ? ok(`JDK ${String(feature)} (${java})`)
      : {
          status: 'problem',
          found: `JDK ${String(feature)} (${java}); nitpicker needs ${String(MINIMUM_JDK)} or newer`,
        };
  });
}

function buildCheck({ projectRoot, config, environment }: DoctorProject): DoctorCheck {
  const build = detectJavaBuild(projectRoot, optionalText(fieldOf(config.java, 'buildTool')));
  const { wrapper, tool, variable } = BUILD_TOOLS[build === 'maven' ? 'maven' : 'gradle'];
  const configured = environment[variable];
  if (configured === undefined || configured === '') {
    if (existsSync(path.join(projectRoot, wrapper))) {
      return { name: tool, status: 'ok', found: `the project's ${wrapper}`, override: variable };
    }
    return { ...startedTool(tool, tool), override: variable };
  }
  return { ...startedTool(tool, configured), override: variable };
}

export function javaDoctor(project: DoctorProject): readonly DoctorCheck[] {
  return [jdkCheck(), buildCheck(project)];
}
