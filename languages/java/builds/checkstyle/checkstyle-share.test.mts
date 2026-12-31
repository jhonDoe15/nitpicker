import { describe, expect, it } from 'vitest';
import {
  nitpickerCheckstyleConfig,
  reportingCheckstyleConfig,
  suppressionsText,
  withGuardChecks,
  withoutSuppressedIds,
} from './checkstyle-config.mts';
import { checkstyleShare } from './checkstyle-share.mts';
import { ALL, GOOGLE_CHECKS, covered, unformatted } from './test-support/google-checks.mts';

const UNFORMATTED: readonly (readonly [string, string | undefined, string])[] = [
  ['the bundled two spaces', undefined, 'Checkstyle,CheckstyleLayout2'],
  ['four spaces', '4', 'Checkstyle,CheckstyleLayout4'],
  ['tabs', 'tab', 'Checkstyle,CheckstyleLayout'],
];

describe('checkstyleShare', () => {
  it('gives the engine the whole configuration a Java run writes for main and test sources', () => {
    const main = [...ALL, 'checkstyle-main.xml'];
    expect(checkstyleShare({ config: covered(ALL), bundled: GOOGLE_CHECKS, guards: ALL })).toEqual({
      rules: 'Checkstyle',
      engine: covered(ALL),
      checkstyle: undefined,
    });
    expect(
      checkstyleShare({ config: covered(main), bundled: GOOGLE_CHECKS, guards: main })?.checkstyle,
    ).toBeUndefined();
  });

  for (const [label, indentation, rules] of UNFORMATTED) {
    it(`gives the engine a whole javaStyle none configuration indented with ${label}, with its layout rule`, () => {
      const config = unformatted(ALL, indentation);
      expect(checkstyleShare({ config, bundled: GOOGLE_CHECKS, guards: ALL })).toEqual({
        rules,
        engine: withoutSuppressedIds(config, suppressionsText('unformatted')),
        checkstyle: undefined,
      });
    });
  }

  it('does not split a javaStyle none configuration a project changed', () => {
    const changed = unformatted(ALL).replace('<module name="TreeWalker">', '$&<module name="X"/>');
    expect(
      checkstyleShare({ config: changed, bundled: GOOGLE_CHECKS, guards: ALL }),
    ).toBeUndefined();
  });

  it('covers the configuration of a Spring Java Format project, which drops two Javadoc layout checks', () => {
    const google = GOOGLE_CHECKS.replace(
      '<module name="TreeWalker">',
      '$&<module name="JavadocParagraph"/><module name="RequireEmptyLineBeforeBlockTagGroup"/>',
    );
    const guards = ['checkstyle-all.xml'];
    const spring = withGuardChecks(
      reportingCheckstyleConfig(nitpickerCheckstyleConfig(google), 'spring'),
      guards,
    );
    expect(spring).not.toContain('JavadocParagraph');
    expect(checkstyleShare({ config: spring, bundled: google, guards })).toEqual({
      rules: 'Checkstyle',
      engine: spring,
      checkstyle: undefined,
    });
  });

  it('does not cover a configuration with any other module or property', () => {
    const guards = ['checkstyle-all.xml'];
    const changed = covered(guards).replace('<module name="TreeWalker">', '$&<module name="X"/>');
    const main = ['checkstyle-main.xml'];
    expect(checkstyleShare({ config: changed, bundled: GOOGLE_CHECKS, guards })).toBeUndefined();
    expect(
      checkstyleShare({ config: covered(guards), bundled: GOOGLE_CHECKS, guards: main }),
    ).toBeUndefined();
  });

  it('does not split a project configuration that changes how Checkstyle reads a file', () => {
    const config = covered(ALL).replace(
      '<module name="TreeWalker">',
      '$&<property name="tabWidth" value="4"/>',
    );
    const project = { suppressions: '<suppressions/>', configFolder: '/work' };
    expect(
      checkstyleShare({ config, bundled: GOOGLE_CHECKS, guards: ALL, project }),
    ).toBeUndefined();
  });
});
