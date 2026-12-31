import { fieldOf, textOf } from '../../../../shared/values/readers.mts';

export type ToolCoordinates = {
  readonly coordinates: readonly string[];
  readonly exclusions?: readonly string[];
};

const JUNIT_PLATFORM_EXCLUSIONS = [
  'org.junit.platform',
  'org.junit.jupiter',
  'org.opentest4j',
  'org.apiguardian',
];

export function toolCoordinates(pinned: unknown): Readonly<Record<string, ToolCoordinates>> {
  function at(name: string): string {
    return textOf(fieldOf(pinned, name));
  }
  return {
    pmd: {
      coordinates: [
        `net.sourceforge.pmd:pmd-cli:${at('pmd')}`,
        `net.sourceforge.pmd:pmd-java:${at('pmd')}`,
      ],
    },
    forbiddenapis: { coordinates: [`de.thetaphi:forbiddenapis:${at('forbiddenapis')}`] },
    spotbugs: { coordinates: [`com.github.spotbugs:spotbugs:${at('spotbugs')}`] },
    spotbugsPlugins: {
      coordinates: [`com.h3xstream.findsecbugs:findsecbugs-plugin:${at('findSecBugs')}`],
    },
    checkstyle: { coordinates: [`com.puppycrawl.tools:checkstyle:${at('checkstyle')}`] },
    errorprone: {
      coordinates: [
        `com.google.errorprone:error_prone_core:${at('errorProne')}`,
        `com.uber.nullaway:nullaway:${at('nullAway')}`,
      ],
    },
    jacoco: { coordinates: [`org.jacoco:org.jacoco.cli:${at('jacoco')}:nodeps`] },
    pit: { coordinates: [`org.pitest:pitest-command-line:${at('pitest')}`] },
    'pit-junit5': {
      coordinates: [`org.pitest:pitest-junit5-plugin:${at('pitestJunit5')}`],
      exclusions: JUNIT_PLATFORM_EXCLUSIONS,
    },
    'pit-testng': { coordinates: [`org.pitest:pitest-testng-plugin:${at('pitestTestng')}`] },
  };
}
