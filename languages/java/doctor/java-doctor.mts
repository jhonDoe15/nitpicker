import { spawnSync } from 'node:child_process';
import {
  checked,
  ok,
  reportedVersion,
  versionFound,
  type Found,
} from '../../../core/doctor/doctor-checks.mts';
import type { DoctorCheck, DoctorProject } from '../../../core/doctor/doctor-types.mts';
import { optionalText, fieldOf } from '../../../shared/values/readers.mts';
import { detectJavaBuild } from '../catalog/java-build.mts';
import { featureJdks, installedJdks, projectJava } from '../maven/jdk/jdk-probe.mts';
import { mavenTarget } from '../maven/maven-command.mts';
import { pinnedMavenVersion } from '../maven/programs/wrapper/maven-wrapper.mts';
import { gradleTarget, pinnedGradleVersion } from '../adapters/gradle-wrapper/gradle-command.mts';
import { floorOf } from '../../../shared/support/versions.mts';

const BUILD_TOOLS = {
  maven: {
    target: mavenTarget,
    tool: 'mvn',
    variable: 'NITPICKER_MAVEN',
    pattern: /Apache Maven (\d+(?:\.\d+)+)/u,
    pinned: pinnedMavenVersion,
  },
  gradle: {
    target: gradleTarget,
    tool: 'gradle',
    variable: 'NITPICKER_GRADLE',
    pattern: /^Gradle (\d+(?:\.\d+)+)/mu,
    pinned: pinnedGradleVersion,
  },
} as const;

type BuildTool = keyof typeof BUILD_TOOLS;

function errorProneCheck(environment: DoctorProject['environment']): DoctorCheck {
  return checked('JDK for Error Prone', 'JAVA_HOME', () => {
    const project = projectJava({ spawn: spawnSync, environment });
    const floor = Number(floorOf('jdkForErrorProne'));
    const able = [project, ...featureJdks(installedJdks({ spawn: spawnSync, environment }))].filter(
      ({ feature }) => feature >= floor,
    );
    const lowest = able.reduce<(typeof able)[number] | undefined>(
      (best, jdk) => (best === undefined || jdk.feature < best.feature ? jdk : best),
      undefined,
    );
    if (lowest !== undefined) {
      return ok(`${String(lowest.feature)} (${lowest.java})`);
    }
    const found = versionFound('jdkForErrorProne', {
      version: String(project.feature),
      at: project.java,
    });
    return { ...found, found: `${found.found}, unless a Gradle toolchain provides one` };
  });
}

function jdkCheck(environment: DoctorProject['environment']): DoctorCheck {
  return checked('JDK', 'JAVA_HOME', () => {
    const { java, feature } = projectJava({ spawn: spawnSync, environment });
    return versionFound('jdk', { version: String(feature), at: java });
  });
}

function toolVersion(build: BuildTool, { projectRoot, environment }: DoctorProject): Found {
  const { target, tool, variable, pattern, pinned } = BUILD_TOOLS[build];
  const configured = environment[variable];
  const { command, args, shell } = target({ projectRoot, configured, args: [] });
  const script = command === 'sh' ? String(args[0]) : command;
  if ((configured ?? '') !== '' || script === tool) {
    const version = reportedVersion(command, { args: [...args, '--version'], pattern, shell });
    return versionFound(build, { version, at: command });
  }
  const version = pinned(projectRoot);
  const at = `${script}, not started`;
  return version === undefined ? ok(at) : versionFound(build, { version, at });
}

function buildCheck(project: DoctorProject): DoctorCheck {
  const declared = optionalText(fieldOf(project.config.java, 'buildTool'));
  const detected = detectJavaBuild(project.projectRoot, declared);
  const build: BuildTool = detected === 'maven' ? 'maven' : 'gradle';
  const { tool, variable } = BUILD_TOOLS[build];
  return checked(tool, variable, () => toolVersion(build, project));
}

export function javaDoctor(project: DoctorProject): readonly DoctorCheck[] {
  return [jdkCheck(project.environment), buildCheck(project), errorProneCheck(project.environment)];
}
