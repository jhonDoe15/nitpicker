import { spawnSync } from 'node:child_process';
import { checked, ok, startedTool } from '../../../core/doctor/doctor-checks.mts';
import type { DoctorCheck, DoctorProject } from '../../../core/doctor/doctor-types.mts';
import { optionalText, fieldOf } from '../../../shared/values/readers.mts';
import { detectJavaBuild } from '../catalog/java-build.mts';
import { projectJava } from '../maven/jdk/jdk-probe.mts';
import { mavenTarget } from '../maven/maven-command.mts';
import { gradleTarget } from '../adapters/gradle-wrapper/gradle-command.mts';

const MINIMUM_JDK = 17;

const BUILD_TOOLS = {
  maven: { target: mavenTarget, tool: 'mvn', variable: 'NITPICKER_MAVEN' },
  gradle: { target: gradleTarget, tool: 'gradle', variable: 'NITPICKER_GRADLE' },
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
  const { target, tool, variable } = BUILD_TOOLS[build === 'maven' ? 'maven' : 'gradle'];
  const configured = environment[variable];
  const check = checked(tool, variable, () => {
    const { command, args, shell } = target({ projectRoot, configured, args: [] });
    const script = command === 'sh' ? String(args[0]) : command;
    return (configured ?? '') === '' && script !== tool
      ? ok(`${script}, not started`)
      : startedTool(tool, command, [...args, '--version'], { shell });
  });
  return { ...check, override: variable };
}

export function javaDoctor(project: DoctorProject): readonly DoctorCheck[] {
  return [jdkCheck(), buildCheck(project)];
}
