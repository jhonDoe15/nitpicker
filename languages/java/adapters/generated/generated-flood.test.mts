import { mkdirSync, mkdtempSync, realpathSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterEach, describe, expect, it } from 'vitest';
import { parseFinding } from '../../../../core/diff/comparison/finding-schema.mts';
import { collapseGeneratedFloods, type FloodFinding } from './generated-flood.mts';

type TestFinding = FloodFinding & {
  readonly identity: string;
  readonly message: string;
  readonly classification: string;
};

const roots: string[] = [];

afterEach(() => {
  for (const root of roots.splice(0)) {
    rmSync(root, { recursive: true, force: true });
  }
});

function project(files: Readonly<Record<string, string>>): string {
  const root = realpathSync(mkdtempSync(path.join(tmpdir(), 'nitpicker-generated-flood-')));
  roots.push(root);
  for (const [file, text] of Object.entries(files)) {
    mkdirSync(path.dirname(path.join(root, file)), { recursive: true });
    writeFileSync(path.join(root, file), text);
  }
  return root;
}

function makeFindings(
  files: readonly string[],
  countPerFile: number,
  options: {
    readonly tool?: string;
    readonly rule?: string;
    readonly classification?: string;
  } = {},
): TestFinding[] {
  const tool = options.tool ?? 'pmd';
  const rule = options.rule ?? 'ExcessivePublicCount';
  const classification = options.classification ?? 'enforceable';
  return files.flatMap((file) =>
    Array.from({ length: countPerFile }, (_, index) => ({
      tool,
      rule,
      path: file,
      identity: `${file}:${String(index)}`,
      message: `Finding ${String(index)}`,
      classification,
    })),
  );
}

describe('collapseGeneratedFloods', () => {
  it('collapses a flood in a real generated tree into one schema-valid summary finding', () => {
    const files = Array.from(
      { length: 5 },
      (_, index) =>
        `service/build/generated/sources/codegen/com/example/Entity${String(index)}.java`,
    );
    const flood = makeFindings(files, 120, { tool: 'checkstyle', rule: 'JavadocMethod' });
    const other: TestFinding = {
      tool: 'pmd',
      rule: 'UnusedLocalVariable',
      path: 'service/src/main/java/com/example/AdminController.java',
      identity: 'admin:1',
      message: 'Unused variable',
      classification: 'enforceable',
    };

    const result = collapseGeneratedFloods([...flood, other]);

    expect(result).toHaveLength(2);
    const [summary, kept] = result;
    expect(summary).toEqual({
      tool: 'checkstyle',
      rule: 'JavadocMethod',
      path: 'service/build/generated',
      identity: 'generated-flood:service/build/generated:checkstyle:JavadocMethod',
      message:
        'service/build/generated has 600 JavadocMethod findings across 5 files (120/file) and looks like generated code. Add it to "exclude" or "generatedFiles" in nitpicker.config.json, or narrow the rule.',
      classification: 'enforceable',
    });
    expect(parseFinding(summary)).toEqual(summary);
    expect(kept).toBe(other);
  });

  it('never collapses hand-written files under src/ that lack a generation signal', () => {
    const tabFiles = Array.from(
      { length: 15 },
      (_, index) => `src/main/java/com/example/Tab${String(index)}.java`,
    );
    const buildPkgFiles = Array.from(
      { length: 5 },
      (_, index) => `src/main/java/com/example/build/Step${String(index)}.java`,
    );
    const root = project(
      Object.fromEntries(
        [...tabFiles, ...buildPkgFiles].map((file) => [file, 'package com.example;\nclass A {}\n']),
      ),
    );
    const findings = [
      ...makeFindings(tabFiles, 159, { tool: 'checkstyle', rule: 'FileTabCharacter' }),
      ...makeFindings(buildPkgFiles, 110, { tool: 'checkstyle', rule: 'Indentation' }),
    ];

    expect(collapseGeneratedFloods(findings, root)).toHaveLength(findings.length);
    expect(collapseGeneratedFloods(findings)).toHaveLength(findings.length);
  });

  it('collapses generator-configured directories and generated folders with their exact generated prefix', () => {
    const mbgFiles = Array.from(
      { length: 5 },
      (_, index) =>
        `mall-mbg/src/main/java/com/macro/mall/model/Entity${String(index)}Example.java`,
    );
    const root = project({
      'mall-mbg/pom.xml': '<project/>',
      'mall-mbg/src/main/resources/generatorConfig.xml':
        '<generatorConfiguration><context id="db"><javaModelGenerator targetPackage="com.macro.mall.model" targetProject="mall-mbg/src/main/java"/></context></generatorConfiguration>',
      ...Object.fromEntries(
        mbgFiles.map((file) => [file, 'package com.macro.mall.model;\nclass Entity {}\n']),
      ),
    });
    const customBuildFiles = Array.from(
      { length: 5 },
      (_, index) => `service/build/dgs/com/example/Type${String(index)}.java`,
    );
    const flatFolderFiles = Array.from(
      { length: 5 },
      (_, index) => `generated-code/pkg/Gen${String(index)}.java`,
    );

    const result = collapseGeneratedFloods(
      [
        ...makeFindings(mbgFiles, 100, { rule: 'RuleConfig' }),
        ...makeFindings(customBuildFiles, 100, { rule: 'RuleBuild' }),
        ...makeFindings(flatFolderFiles, 100, { rule: 'RuleDir' }),
      ],
      root,
    );

    expect(result.map(({ path: findingPath, rule }) => ({ path: findingPath, rule }))).toEqual([
      { path: 'mall-mbg/src/main/java/com/macro/mall/model', rule: 'RuleConfig' },
      { path: 'service/build', rule: 'RuleBuild' },
      { path: 'generated-code', rule: 'RuleDir' },
    ]);
  });

  it('narrows single-module generated files under src/ to their subpackage when it is a minority of the project', () => {
    const generatedFiles = Array.from(
      { length: 5 },
      (_, index) => `src/main/java/com/example/dto/Dto${String(index)}.java`,
    );
    const handFiles = Array.from(
      { length: 12 },
      (_, index) => `src/main/java/com/example/service/Service${String(index)}.java`,
    );
    const root = project({
      ...Object.fromEntries(
        generatedFiles.map((file) => [
          file,
          'package com.example.dto;\n@Generated("custom-codegen")\nclass Dto {}\n',
        ]),
      ),
      ...Object.fromEntries(
        handFiles.map((file) => [file, 'package com.example.service;\nclass Service {}\n']),
      ),
    });

    const result = collapseGeneratedFloods(
      makeFindings(generatedFiles, 100, { tool: 'checkstyle', rule: 'JavadocMethod' }),
      root,
    );

    expect(result).toEqual([
      {
        tool: 'checkstyle',
        rule: 'JavadocMethod',
        path: 'src/main/java/com/example/dto',
        identity: 'generated-flood:src/main/java/com/example/dto:checkstyle:JavadocMethod',
        message:
          'src/main/java/com/example/dto has 500 JavadocMethod findings across 5 files (100/file) and looks like generated code. Add it to "exclude" or "generatedFiles" in nitpicker.config.json, or narrow the rule.',
        classification: 'enforceable',
      },
    ]);
  });

  it('names the files instead of suggesting excluding src or a prefix that holds most of the project', () => {
    const scattered = [
      'src/main/java/a/Gen0.java',
      'src/main/java/b/Gen1.java',
      'src/main/java/c/Gen2.java',
      'src/main/java/d/Gen3.java',
      'src/main/java/e/Gen4.java',
      'src/main/java/f/Gen5.java',
    ];
    const scatteredRoot = project(
      Object.fromEntries(
        scattered.map((file) => [file, '// auto-generated\npackage x;\nclass G {}\n']),
      ),
    );
    const mixed = Array.from(
      { length: 5 },
      (_, index) => `app/src/main/java/com/example/Gen${String(index)}.java`,
    );
    const mixedRoot = project({
      ...Object.fromEntries(
        mixed.map((file) => [
          file,
          'package com.example;\n@javax.annotation.Generated("tool")\nclass G {}\n',
        ]),
      ),
      'app/src/main/java/com/example/Hand.java': 'package com.example;\nclass Hand {}\n',
      'other/src/main/java/com/example/Other.java': 'package com.example;\nclass Other {}\n',
    });

    const scatteredResult = collapseGeneratedFloods(
      makeFindings(scattered, 100, { tool: 'pmd', rule: 'ExcessivePublicCount' }),
      scatteredRoot,
    );
    const mixedResult = collapseGeneratedFloods(
      makeFindings(mixed, 100, {
        tool: 'pmd',
        rule: 'TooManyMethods',
        classification: 'descriptive',
      }),
      mixedRoot,
    );

    expect(scatteredResult).toEqual([
      {
        tool: 'pmd',
        rule: 'ExcessivePublicCount',
        path: 'src/main/java/a/Gen0.java',
        identity: 'generated-flood:src:pmd:ExcessivePublicCount',
        message:
          '6 files (src/main/java/a/Gen0.java, src/main/java/b/Gen1.java, src/main/java/c/Gen2.java, src/main/java/d/Gen3.java, src/main/java/e/Gen4.java and 1 more) have 600 ExcessivePublicCount findings (100/file) and look like generated code. Add those files to "exclude" or "generatedFiles" in nitpicker.config.json, or narrow the rule.',
        classification: 'enforceable',
      },
    ]);
    expect(parseFinding(scatteredResult[0])).toEqual(scatteredResult[0]);

    expect(mixedResult).toEqual([
      {
        tool: 'pmd',
        rule: 'TooManyMethods',
        path: 'app/src/main/java/com/example/Gen0.java',
        identity: 'generated-flood:app:pmd:TooManyMethods',
        message:
          '5 files (app/src/main/java/com/example/Gen0.java, app/src/main/java/com/example/Gen1.java, app/src/main/java/com/example/Gen2.java, app/src/main/java/com/example/Gen3.java, app/src/main/java/com/example/Gen4.java) have 500 TooManyMethods findings (100/file) and look like generated code. Add those files to "exclude" or "generatedFiles" in nitpicker.config.json, or narrow the rule.',
        classification: 'descriptive',
      },
    ]);
  });

  it('uses the module prefix when a submodule with generated headers is a minority of the project', () => {
    const generated = Array.from(
      { length: 5 },
      (_, index) => `services/mall-mbg/src/main/java/com/example/Gen${String(index)}.java`,
    );
    const others = Array.from(
      { length: 12 },
      (_, index) => `services/mall-admin/src/main/java/com/example/Admin${String(index)}.java`,
    );
    const root = project({
      ...Object.fromEntries(
        generated.map((file) => [file, '// @generated\npackage com.example;\nclass G {}\n']),
      ),
      ...Object.fromEntries(others.map((file) => [file, 'package com.example;\nclass A {}\n'])),
    });

    const result = collapseGeneratedFloods(
      makeFindings(generated, 100, { tool: 'pmd', rule: 'RuleA' }),
      root,
    );

    expect(result).toHaveLength(1);
    expect(result[0]?.path).toBe('services/mall-mbg');
  });

  it('keeps findings untouched below thresholds, on tool-errors, or on root-level paths', () => {
    const fourFiles = Array.from(
      { length: 4 },
      (_, index) => `build/generated/com/example/File${String(index)}.java`,
    );
    const fiveFiles = Array.from(
      { length: 5 },
      (_, index) => `build/generated/com/example/Low${String(index)}.java`,
    );
    const rootFiles = Array.from({ length: 5 }, (_, index) => `Root${String(index)}.java`);

    const unlabelled: FloodFinding[] = fiveFiles.flatMap((file) =>
      Array.from({ length: 100 }, () => ({ tool: 'pmd', rule: 'RuleC', path: file })),
    );

    expect(collapseGeneratedFloods(makeFindings(fourFiles, 150))).toHaveLength(600);
    expect(collapseGeneratedFloods(makeFindings(fiveFiles, 99))).toHaveLength(495);
    expect(
      collapseGeneratedFloods(makeFindings(fiveFiles, 100, { classification: 'tool-error' })),
    ).toHaveLength(500);
    expect(collapseGeneratedFloods(makeFindings(rootFiles, 100))).toHaveLength(500);
    expect(collapseGeneratedFloods(makeFindings(['.'], 500))).toHaveLength(500);
    expect(collapseGeneratedFloods(unlabelled)[0]?.classification).toBe('enforceable');
  });
});
