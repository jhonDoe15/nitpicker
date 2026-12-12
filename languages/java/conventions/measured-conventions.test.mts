import { describe, expect, it } from 'vitest';
import { JAVA_CONVENTIONS } from '../catalog/conventions/java-conventions.mts';
import { KOTLIN_CONVENTIONS } from '../catalog/conventions/kotlin-conventions.mts';
import { MEASURED_JAVA_CONVENTIONS, MEASURED_KOTLIN_CONVENTIONS } from './measured-conventions.mts';

describe('measured JVM conventions', () => {
  it('measure every catalog convention except the declared-only runners', () => {
    const unmeasured = [...MEASURED_JAVA_CONVENTIONS, ...MEASURED_KOTLIN_CONVENTIONS]
      .filter((convention) => convention.measure === undefined)
      .map(({ id }) => id);

    expect(unmeasured).toEqual(['kotlin.detachedWorkRunners']);
  });

  it('keep the catalog order', () => {
    expect(MEASURED_JAVA_CONVENTIONS.map(({ id }) => id)).toEqual(
      JAVA_CONVENTIONS.map(({ id }) => id),
    );
    expect(MEASURED_KOTLIN_CONVENTIONS.map(({ id }) => id)).toEqual(
      KOTLIN_CONVENTIONS.map(({ id }) => id),
    );
  });
});
