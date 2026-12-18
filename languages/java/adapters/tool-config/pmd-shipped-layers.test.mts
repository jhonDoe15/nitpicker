import { readFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';
import { MAIN_RULESET, NITPICKER_RULESET, TEST_RULESET } from './layer-files.mts';
import { layerPmdRulesets } from './test-support/pmd-layer-views.mts';

const project = (
  rules: string[],
) => `<ruleset name="project" xmlns="http://pmd.sourceforge.net/ruleset/2.0.0">
  <description>p</description>
${rules.join('\n')}
</ruleset>`;

const layer = (rules: string[]) =>
  layerPmdRulesets({
    nitpickerPath: NITPICKER_RULESET,
    nitpickerText: readFileSync(NITPICKER_RULESET, 'utf8'),
    testText: readFileSync(TEST_RULESET, 'utf8'),
    mainPath: MAIN_RULESET,
    mainText: readFileSync(MAIN_RULESET, 'utf8'),
    projectText: project(rules),
    projectWins: true,
  });

const HEADER = '<?xml version="1.0" encoding="UTF-8"?>\n';
const PROJECT_OPEN = '<ruleset name="project" xmlns="http://pmd.sourceforge.net/ruleset/2.0.0">';
const references = (text: string) =>
  [...text.matchAll(/<rule ref="([^"]+)"/gu)].map(([, ref]) => ref);
const excludes = (text: string) =>
  [...text.matchAll(/<exclude name="([^"]+)"/gu)].map(([, name]) => name);

describe("the shipped PMD ruleset under a project's ruleset", () => {
  it('re-enables exactly the rules nitpicker leaves out when the project names their categories', () => {
    const layers = layer([
      '  <rule ref="category/java/performance.xml"/>',
      '  <rule ref="category/java/multithreading.xml"/>',
      '  <rule ref="category/java/security.xml"/>',
    ]);

    expect(references(layers.project ?? '')).toEqual([
      'category/java/performance.xml/AvoidInstantiatingObjectsInLoops',
      'category/java/performance.xml/TooFewBranchesForSwitch',
      'category/java/performance.xml/InsufficientStringBufferDeclaration',
      'category/java/multithreading.xml/AvoidUsingVolatile',
      'category/java/multithreading.xml/DoNotUseThreads',
      'category/java/multithreading.xml/UseConcurrentHashMap',
    ]);
    expect(layers.replaced).toEqual([]);
    expect(references(layers.main ?? '')).toEqual([MAIN_RULESET]);
    expect(excludes(layers.main ?? '')).toEqual([]);
  });

  it("runs a rule the project sets once, with the project's priority", () => {
    const layers = layer([
      '  <rule ref="category/java/multithreading.xml"/>',
      '  <rule ref="category/java/multithreading.xml/AvoidSynchronizedStatement">',
      '    <priority>1</priority>',
      '  </rule>',
    ]);

    expect(layers.replaced).toEqual(['AvoidSynchronizedStatement']);
    expect(excludes(layers.nitpicker)).toEqual(['AvoidSynchronizedStatement']);
    expect(layers.project).toBe(
      [
        `${HEADER}${PROJECT_OPEN}`,
        '  <description>p</description>',
        '  <rule ref="category/java/multithreading.xml/AvoidUsingVolatile"/>',
        '  <rule ref="category/java/multithreading.xml/DoNotUseThreads"/>',
        '  <rule ref="category/java/multithreading.xml/UseConcurrentHashMap"/>',
        '  <rule ref="category/java/multithreading.xml/AvoidSynchronizedStatement">',
        '    <priority>1</priority>',
        '  </rule>',
        '</ruleset>',
        '',
      ].join('\n'),
    );
  });

  it("keeps nitpicker's suppression on a tuned rule the project sets", () => {
    const layers = layer([
      '  <rule ref="category/java/multithreading.xml/DontCallThreadRun">',
      '    <priority>2</priority>',
      '  </rule>',
    ]);

    expect(layers.replaced).toEqual(['DontCallThreadRun']);
    expect(layers.project).toBe(
      [
        `${HEADER}${PROJECT_OPEN}`,
        '  <description>p</description>',
        '  <rule ref="category/java/multithreading.xml/DontCallThreadRun">',
        '    <priority>2</priority>',
        '    <properties>',
        '      <property name="violationSuppressXPath" value=".[*[1][self::SuperExpression]]"/>',
        '    </properties>',
        '  </rule>',
        '</ruleset>',
        '',
      ].join('\n'),
    );
  });

  it('keeps a security rule the project sets on main sources only', () => {
    const layers = layer([
      '  <rule ref="category/java/security.xml"/>',
      '  <rule ref="category/java/security.xml/HardCodedCryptoKey">',
      '    <priority>1</priority>',
      '  </rule>',
    ]);

    expect(references(layers.project ?? '')).toEqual([]);
    expect(layers.replaced).toEqual([]);
    expect(layers.main).toBe(
      [
        `${HEADER}<ruleset name="nitpicker-main-rules" xmlns="http://pmd.sourceforge.net/ruleset/2.0.0">`,
        "  <description>Nitpicker's main-only PMD rules, with the project's settings over them.</description>",
        `  <rule ref="${MAIN_RULESET}">`,
        '    <exclude name="HardCodedCryptoKey"/>',
        '  </rule>',
        '  <rule ref="category/java/security.xml/HardCodedCryptoKey">',
        '    <priority>1</priority>',
        '  </rule>',
        '</ruleset>',
        '',
      ].join('\n'),
    );
  });

  it('keeps AbstractClassWithoutAbstractMethod on main sources with its @MappedSuperclass suppression', () => {
    const layers = layer([
      '  <rule ref="category/java/bestpractices.xml"/>',
      '  <rule ref="category/java/bestpractices.xml/AbstractClassWithoutAbstractMethod">',
      '    <priority>2</priority>',
      '  </rule>',
    ]);

    expect(references(layers.project ?? '')).not.toContain(
      'category/java/bestpractices.xml/AbstractClassWithoutAbstractMethod',
    );
    expect(layers.replaced).toEqual([]);
    expect(excludes(layers.main ?? '')).toEqual(['AbstractClassWithoutAbstractMethod']);
    expect(layers.main).toContain('jakarta.persistence.MappedSuperclass');
    expect(layers.main).toContain('javax.persistence.MappedSuperclass');
  });

  it('keeps DoNotCallGarbageCollectionExplicitly on main sources even when the project names errorprone', () => {
    const layers = layer([
      '  <rule ref="category/java/errorprone.xml"/>',
      '  <rule ref="category/java/errorprone.xml/DoNotCallGarbageCollectionExplicitly">',
      '    <priority>2</priority>',
      '  </rule>',
    ]);

    expect(references(layers.project ?? '')).not.toContain(
      'category/java/errorprone.xml/DoNotCallGarbageCollectionExplicitly',
    );
    expect(layers.replaced).toEqual([]);
    expect(excludes(layers.main ?? '')).toEqual(['DoNotCallGarbageCollectionExplicitly']);
    expect(references(layers.main ?? '')).toEqual([
      MAIN_RULESET,
      'category/java/errorprone.xml/DoNotCallGarbageCollectionExplicitly',
    ]);
  });
});
