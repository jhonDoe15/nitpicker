import { describe, expect, it } from 'vitest';
import { errorProneChecks } from '../checks/checks-docs.mts';
import { isClassExempt } from './class-exemptions.mts';

const CHECKS = errorProneChecks();

const FINAL = '[FieldCanBeFinal] This field is only assigned during initialization';
const UTILITY =
  '[PrivateConstructorForUtilityClass] Classes which are not intended to be instantiated';
function exempt(message: string, classAnnotations: readonly string[] | undefined): boolean {
  return isClassExempt({ message, classAnnotations }, CHECKS.classExemptions);
}

describe('class exemptions', () => {
  it('no longer spares FieldCanBeFinal, which pmd/FieldCanBeFinal reports instead', () => {
    expect(exempt(FINAL, ['jakarta.persistence.Entity'])).toBe(false);
  });

  it('drops PrivateConstructorForUtilityClass on Spring configuration and ArchUnit classes only', () => {
    expect([
      exempt(UTILITY, [
        'org.springframework.boot.autoconfigure.SpringBootApplication',
        'org.springframework.boot.SpringBootConfiguration',
        'org.springframework.context.annotation.Configuration',
      ]),
      exempt(UTILITY, [
        'org.springframework.boot.test.context.TestConfiguration',
        'org.springframework.context.annotation.Configuration',
      ]),
      exempt(UTILITY, ['com.tngtech.archunit.junit.AnalyzeClasses']),
      exempt(UTILITY, ['org.springframework.stereotype.Service']),
      exempt(UTILITY, ['jakarta.persistence.Entity']),
    ]).toStrictEqual([true, true, true, false, false]);
  });

  it('keeps every other check, whatever the class is annotated with', () => {
    expect(exempt('[MethodCanBeStatic] Can be static', ['jakarta.persistence.Entity'])).toBe(false);
  });
});

describe('a diagnostic that names no check', () => {
  it('is not exempt', () => {
    expect([isClassExempt({}, CHECKS.classExemptions), exempt('no check here', [])]).toEqual([
      false,
      false,
    ]);
  });
});
