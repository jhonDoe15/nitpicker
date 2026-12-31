import { unformattedCheckstyle } from '../../../adapters/tool-config/checkstyle/unformatted-checks.mts';
import {
  checkModules,
  nitpickerCheckstyleConfig,
  reportingCheckstyleConfig,
  withGuardChecks,
} from '../checkstyle-config.mts';

export const ALL = ['checkstyle-all.xml'];
export const GOOGLE_CHECKS = [
  '<module name="Checker">',
  '  <module name="FileTabCharacter"/>',
  '  <module name="TreeWalker">',
  '    <module name="GoogleNonConstantFieldName"/>',
  '    <module name="MethodName"><property name="format" value="^[a-z]$"/></module>',
  '    <module name="IllegalTokenText"><property name="format" value="x"/></module>',
  '    <module name="TodoComment"><property name="id" value="TodoFormat"/></module>',
  '    <module name="WhitespaceAround"/>',
  '    <module name="LeftCurly"><property name="id" value="LeftCurlyEol"/></module>',
  '    <module name="LeftCurly"><property name="id" value="LeftCurlyNl"/></module>',
  '    <module name="Indentation"><property name="basicOffset" value="2"/>' +
    '<property name="braceAdjustment" value="2"/><property name="caseIndent" value="2"/>' +
    '<property name="arrayInitIndent" value="2"/></module>',
  '  </module>',
  '</module>',
].join('\n');

export function covered(guards: readonly string[]): string {
  return withGuardChecks(
    reportingCheckstyleConfig(nitpickerCheckstyleConfig(GOOGLE_CHECKS), 'formatted'),
    guards,
  );
}

export function unformatted(guards: readonly string[], indentation?: string): string {
  return withGuardChecks(
    reportingCheckstyleConfig(
      unformattedCheckstyle(nitpickerCheckstyleConfig(GOOGLE_CHECKS), indentation),
      'unformatted',
    ),
    guards,
  );
}

export function namesOf(config: string | undefined): string[] {
  return checkModules(config ?? '')
    .map((module) => /name="([^"]+)"/u.exec(module)?.[1] ?? '')
    .toSorted();
}
