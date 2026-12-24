import { describe, expect, it } from 'vitest';
import {
  ERRORPRONE,
  errorproneDeclarations,
  errorproneLayers,
  readDeclaredBuild,
  sourceOf,
} from '../test-support/declared-views.mts';

const flagsOf = (files: Readonly<Record<string, string>>) =>
  errorproneDeclarations(readDeclaredBuild(sourceOf(files))).map(({ setting }) => setting);

const GROOVY = `import net.ltgt.gradle.errorprone.CheckSeverity
plugins { id 'java'; id 'net.ltgt.errorprone' version '4.1.0' }
dependencies { errorprone 'com.google.errorprone:error_prone_core:2.50.0' }
tasks.withType(JavaCompile).configureEach {
    options.errorprone {
        disableWarningsInGeneratedCode = true
        disable('UnusedVariable', 'ReferenceEquality')
        enable 'ReturnMissingNullable'
        check('MissingDefault', CheckSeverity.ERROR)
        option('NullAway:AnnotatedPackages', 'com.example')
        option('Var:Strict')
        excludedPaths = '.*/build/generated/.*'
        errorproneArgs.add('-XepOpt:NullAway:ExcludedFieldAnnotations=com.example.Wired')
    }
}
`;
const KOTLIN = `import net.ltgt.gradle.errorprone.errorprone
import net.ltgt.gradle.nullaway.nullaway
tasks.withType<JavaCompile>().configureEach {
    options.errorprone.ignoreSuppressionAnnotations.set(true)
    options.errorprone.nullaway {
        annotatedPackages.add("com.example")
        checkOptionalEmptiness.set(true)
    }
}
`;
const POM = `<project><build><plugins><plugin>
  <artifactId>maven-compiler-plugin</artifactId>
  <configuration><compilerArgs>
    <arg>-XDcompilePolicy=simple</arg>
    <arg>-Xplugin:ErrorProne -XepAllDisabledChecksAsWarnings -Xep:\${ep.check}:WARN -XepOpt:Var:Strict</arg>
  </compilerArgs></configuration>
</plugin></plugins></build>
<properties><ep.check>FieldMissingNullable</ep.check></properties>
</project>`;

describe('the Error Prone flags a build declares', () => {
  it('reads the options.errorprone block of the Gradle plugin as flags', () => {
    expect(flagsOf({ 'build.gradle': GROOVY })).toEqual([
      '-XepDisableWarningsInGeneratedCode',
      '-Xep:UnusedVariable:OFF',
      '-Xep:ReferenceEquality:OFF',
      '-Xep:ReturnMissingNullable:WARN',
      '-Xep:MissingDefault:ERROR',
      '-XepOpt:NullAway:AnnotatedPackages=com.example',
      '-XepOpt:Var:Strict=true',
      '-XepExcludedPaths:.*/build/generated/.*',
      '-XepOpt:NullAway:ExcludedFieldAnnotations=com.example.Wired',
    ]);
  });

  it('reads the Kotlin DSL and the nullaway extension', () => {
    expect(flagsOf({ 'app/build.gradle.kts': KOTLIN })).toEqual([
      '-XepIgnoreSuppressionAnnotations',
      '-XepOpt:NullAway:AnnotatedPackages=com.example',
      '-XepOpt:NullAway:CheckOptionalEmptiness=true',
    ]);
  });

  it('reads the flags after -Xplugin:ErrorProne in the compilerArgs, with properties resolved', () => {
    expect(flagsOf({ 'pom.xml': POM })).toEqual([
      '-XepAllDisabledChecksAsWarnings',
      '-Xep:FieldMissingNullable:WARN',
      '-XepOpt:Var:Strict',
    ]);
  });

  it('reads plain compilerArgs of a Gradle build without the plugin', () => {
    const build = `tasks.withType(JavaCompile) {
    options.compilerArgs += ['-XDcompilePolicy=simple', '-Xplugin:ErrorProne -Xep:BadImport:OFF']
}
`;

    expect(flagsOf({ 'build.gradle': build })).toEqual(['-Xep:BadImport:OFF']);
  });
});

describe('the Error Prone flags each precedence runs with', () => {
  const declared = (flags: string[]) => flags.map((setting) => ({ setting, file: 'build.gradle' }));
  const layered = (flags: string[], projectWins: boolean) =>
    errorproneLayers(declared(flags), { projectWins });

  it('never turns a check off, and turns one nitpicker disables on only when the project wins', () => {
    const flags = ['-Xep:ReferenceEquality:OFF', '-Xep:UnusedVariable:OFF', '-Xep:UnusedVariable'];

    expect(layered(flags, true)).toEqual({
      flags: ['-Xep:UnusedVariable:WARN'],
      notApplied: declared(['-Xep:ReferenceEquality:OFF']),
    });
    expect(layered(flags, false)).toEqual({
      flags: [],
      notApplied: declared(['-Xep:ReferenceEquality:OFF', '-Xep:UnusedVariable']),
    });
  });

  it('adds checks nitpicker leaves at their default under every ordering', () => {
    expect(layered(['-Xep:ReturnMissingNullable:ERROR'], false).flags).toEqual([
      '-Xep:ReturnMissingNullable:WARN',
    ]);
  });

  it('drops NullAway, unknown checks and the flags that would turn checks off or narrow NullAway', () => {
    const dropped = [
      '-Xep:NullAway:ERROR',
      '-Xep:NoSuchCheck:WARN',
      '-XepOpt:NullAway:AnnotatedPackages=com.example',
      '-XepOpt:NullAway:UnannotatedSubPackages=com.example.gen',
      '-XepOpt:CheckReturnValue:Packages=com.example',
      '-XepAllDisabledChecksAsWarnings',
      '-XepDisableAllChecks',
      '-XepPatchChecks:MissingOverride',
    ];

    expect(layered(dropped, true)).toEqual({ flags: [], notApplied: declared(dropped) });
  });

  it('keeps nitpicker turning off what it already turns off, and skips what it already runs', () => {
    expect(layered(['-Xep:UnusedVariable:OFF', '-Xep:MissingBraces:WARN'], true)).toEqual({
      flags: [],
      notApplied: [],
    });
  });

  it('adds the project exclusions and NullAway annotation lists to nitpicker values', () => {
    const flags = [
      '-XepExcludedPaths:.*/gen/.*',
      '-XepExcludedPaths:.*/proto/.*',
      '-XepOpt:NullAway:ExcludedFieldAnnotations=com.example.Wired',
      '-XepOpt:Var:Strict=true',
    ];
    const result = layered(flags, false).flags;

    expect(result[0]).toBe('-XepOpt:Var:Strict=true');
    expect(result[1]).toMatch(
      /^-XepOpt:NullAway:ExcludedFieldAnnotations=.*org\.mockito\.Mock,.*com\.example\.Wired$/u,
    );
    expect(result[2]).toBe('-XepExcludedPaths:(?:.*/gen/.*)|(?:.*/proto/.*)');
    expect(result).toHaveLength(3);
  });

  it('applies only the NullAway options and excluded paths that keep every source checked', () => {
    const kept = ['-XepOpt:NullAway:JSpecifyMode=true', '-XepOpt:NullAway:CheckContracts=true'];
    const dropped = [
      '-XepOpt:NullAway:SuppressionNameAliases=Quiet',
      '-XepOpt:NullAway:CastToNonNullMethod=com.example.Cast.of',
      '-XepOpt:NullAway:CheckOptionalEmptiness=false',
      '-XepExcludedPaths:.*',
      '-XepExcludedPaths:.*/src/main/.*',
      '-XepExcludedPaths:(x',
      '-XepDisableWarningsInGeneratedCode',
    ];
    const result = layered([...kept, ...dropped], true);

    expect(result.flags).toEqual(kept);
    expect(result.notApplied.map(({ setting }) => setting)).toEqual(dropped);
    expect(flagsOf({ 'build.gradle': 'nullaway { jspecifyMode = true }\n' })).toEqual([
      '-XepOpt:NullAway:JSpecifyMode=true',
    ]);
  });

  it('applies no flag declared under a condition', () => {
    const build =
      "tasks.withType(JavaCompile) { if (ci) { options.errorprone { enable('Var') } } }\n";
    const declarations = errorproneDeclarations(
      readDeclaredBuild(sourceOf({ 'build.gradle': build })),
    );
    const result = errorproneLayers(declarations, { projectWins: true });

    expect(result.flags).toEqual([]);
    expect(result.notApplied.map(({ setting }) => setting)).toEqual(["enable('Var')"]);
  });

  it('honours the suppression switches only when the project wins', () => {
    expect(layered(['-XepIgnoreSuppressionAnnotations'], true).flags).toEqual([
      '-XepIgnoreSuppressionAnnotations',
    ]);
    expect(layered(['-XepIgnoreSuppressionAnnotations'], false).notApplied).toHaveLength(1);
  });
});

describe('the notice about Error Prone flags', () => {
  it('names the flags an opted-in run leaves out', () => {
    const declarations = [
      { setting: '-Xep:ReferenceEquality:OFF', file: 'build.gradle' },
      { setting: '-Xep:Var:WARN', file: 'build.gradle' },
    ];

    expect(ERRORPRONE.notice(declarations, { nitpickerFirst: false })).toEqual([
      "Error Prone runs nitpicker's checks with your flags laid over them; not applied from your build, because they would drop findings or name no check nitpicker's Error Prone has: -Xep:ReferenceEquality:OFF (build.gradle)",
    ]);
    expect(ERRORPRONE.notice(declarations.slice(1), { nitpickerFirst: false })).toEqual([]);
  });

  it('fails when the opted-in build declares no flags', () => {
    expect(() =>
      ERRORPRONE.choice({ scripts: [], poms: [] }, { layers: { nitpickerFirst: false }, root: '' }),
    ).toThrow(
      /^"tools\.errorprone\.precedence" lists "project" but Error Prone settings in the build .* is missing: .*$/u,
    );
  });
});

describe('Error Prone settings at the edges', () => {
  const inBlock = (body: string) =>
    flagsOf({
      'build.gradle': `tasks.withType(JavaCompile) {\n    options.errorprone {\n${body}\n    }\n}\n`,
    });

  it('reads a check without a severity, and drops a check or option not named by a literal', () => {
    expect(
      inBlock(`check('MissingOverride', CheckSeverity.DEFAULT)
check(checkName, CheckSeverity.ERROR)
option(optionName)
option('Var:Strict')`),
    ).toEqual(['-Xep:MissingOverride', '-XepOpt:Var:Strict=true']);
  });

  it('reads a boolean setting only when it is true, in parentheses or not', () => {
    expect(
      inBlock(`disableAllChecks = false
allErrorsAsWarnings = (true)
enabled = true`),
    ).toEqual(['-XepAllErrorsAsWarnings']);
    expect(inBlock('enabled = false')).toEqual(['errorprone.enabled = false']);
  });

  it('reads no NullAway option from a switch that is off', () => {
    expect(flagsOf({ 'build.gradle': 'nullaway { checkContracts = false }\n' })).toEqual([]);
  });

  it('skips an unreadable flag and one that only repeats how nitpicker reports', () => {
    const declared = ['-Xep:Var:$level', '-XepAllErrorsAsWarnings'].map((setting) => ({
      setting,
      file: 'build.gradle',
    }));

    expect(errorproneLayers(declared, { projectWins: true })).toEqual({
      flags: [],
      notApplied: declared.slice(0, 1),
    });
  });

  it('runs an opted-in build with the flags it declares', () => {
    const build = readDeclaredBuild(
      sourceOf({
        'build.gradle':
          "tasks.withType(JavaCompile) { options.errorprone { enable 'ReturnMissingNullable' } }\n",
      }),
    );

    expect(ERRORPRONE.choice(build, { layers: { nitpickerFirst: false }, root: '' })).toEqual({
      arguments: ['-Xep:ReturnMissingNullable:WARN'],
      files: [],
    });
  });
});
