import { readFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { GRADLE_DIRECTORY } from '../../catalog/java-build.mts';

const LINES = readFileSync(path.join(GRADLE_DIRECTORY, 'nitpicker.init.gradle'), 'utf8').split(
  '\n',
);

const BRACES: Readonly<Record<string, number>> = { '{': 1, '}': -1 };

function braceBalance(line: string): number {
  return Array.from(line).reduce((balance, char) => balance + (BRACES[char] ?? 0), 0);
}

function blockStartingWith(anchor: string): string[] {
  const start = LINES.findIndex((line) => line.trim() === anchor);
  const block: string[] = [];
  let depth = 0;
  for (const line of LINES.slice(start)) {
    block.push(line.trim());
    depth += braceBalance(line);
    if (depth === 0) {
      break;
    }
  }
  return block;
}

function linesContaining(text: string): string[] {
  return LINES.filter((line) => line.includes(text)).map((line) => line.trim());
}

const RUN_NODE =
  'def runNode = { File script, List<String> arguments, String failure, Map environment = [:] ->';

describe('the Gradle init script node runner', () => {
  it('reports a node that cannot start as clearly as a node that exits non-zero', () => {
    expect(blockStartingWith(RUN_NODE)).toEqual([
      RUN_NODE,
      "def served = nodeCalls.run(script, 'main', [arguments], environment)",
      'if (served != null) {',
      'if (served.status != 0) {',
      `throw new GradleException("\${failure}: \${processFailure(nodeCommand, served.status, served.log)}")`,
      '}',
      'return',
      '}',
      'def process',
      'try {',
      'def builder = new ProcessBuilder([nodeCommand, script.absolutePath] + arguments).redirectErrorStream(true)',
      'builder.environment().putAll(environment)',
      'process = builder.start()',
      '} catch (IOException error) {',
      `throw new GradleException("\${failure}: could not run \${nodeCommand}: \${error.message}")`,
      '}',
      "def log = process.inputStream.getText('UTF-8')",
      'def exit = process.waitFor()',
      'if (exit != 0) {',
      `throw new GradleException("\${failure}: \${processFailure(nodeCommand, exit, log)}")`,
      '}',
      '}',
    ]);
  });
});

describe('the Gradle init script and the formatter style', () => {
  it('reads the style and the indentation from project properties, google and two spaces by default', () => {
    expect(linesContaining("nitpickerArgument('nitpicker.java.")).toEqual([
      "def javaStyle = nitpickerArgument('nitpicker.java.style') ?: 'google'",
      "def javaIndentation = nitpickerArgument('nitpicker.java.indentation') ?: '2'",
      "def javaFormatterVersion = nitpickerArgument('nitpicker.java.formatterVersion')",
      "def javaFormatterFlags = (nitpickerArgument('nitpicker.java.formatterFlags') ?: '').toString().split(',').findAll { it }",
    ]);
  });

  it('runs a formatter only for the styles nitpicker has one for, not for none or spring', () => {
    expect(linesContaining('def javaFormatterRuns')).toEqual([
      "def javaFormatterRuns = !(javaStyle in ['none', 'spring'])",
    ]);
  });

  it('puts the palantir jar on the formatter classpath for palantir, the google jar when one runs', () => {
    expect(blockStartingWith("if (javaStyle == 'palantir') {")).toEqual([
      "if (javaStyle == 'palantir') {",
      `nitpickerFormat "com.palantir.javaformat:palantir-java-format:\${javaFormatterVersion ?: pinned.palantirJavaFormat}"`,
      '} else if (javaFormatterRuns) {',
      `nitpickerFormat "com.google.googlejavaformat:google-java-format:\${javaFormatterVersion ?: pinned.googleJavaFormat}"`,
      '}',
    ]);
  });

  it('runs the formatter main class and flags that belong to the style, and nothing for none', () => {
    expect(blockStartingWith("tasks.register('nitpickerFormat') { task ->")).toEqual([
      "tasks.register('nitpickerFormat') { task ->",
      "group = 'nitpicker'",
      'enabled = javaFormatterRuns',
      'onlyIf {',
      'if (!javaFiles().isEmpty()) {',
      'return true',
      '}',
      'reportDir.get().asFile.mkdirs()',
      "reportDir.get().file('format.txt').asFile.text = ''",
      "reportDir.get().file('format-errors.txt').asFile.text = ''",
      "reportDir.get().file('format-files.txt').asFile.text = '0'",
      'false',
      '}',
      "def formatterName = javaStyle == 'palantir' ? 'palantir-java-format' : 'google-java-format'",
      "def formatterMain = javaStyle == 'palantir'",
      "? 'com.palantir.javaformat.java.Main' : 'com.google.googlejavaformat.java.Main'",
      'def checkFormatExit = { File errorsFile, Collection<String> passed, int exit, String errors ->',
      'def lines = errors.readLines().findAll { it.trim() && !(it ==~ /^(?:NOTE: )?Picked up .*/) }',
      'def unread = []',
      'def at = 0',
      'while (at < lines.size()) {',
      'def found = lines[at] =~ /^(.+):\\d+:\\d+: error: .*$/',
      'if (!found.matches() || !passed.contains(found.group(1))) {',
      'unread = []',
      'break',
      '}',
      'unread << lines[at]',
      'def caret = { int index -> index < lines.size() && lines[index] ==~ /^\\s*\\^\\s*$/ }',
      'at += caret(at + 1) ? 2 : (caret(at + 2) ? 3 : 1)',
      '}',
      'def noneUnread = unread.isEmpty()',
      "errorsFile.setText(noneUnread ? '' : unread.join('\\n'), 'UTF-8')",
      'if (exit != 0 && noneUnread) {',
      'throw new GradleException(',
      `"\${formatterName} failed with exit code \${exit}: \${lines.take(20).join('\\n')}")`,
      '}',
      '}',
      'doLast {',
      'def directory = reportDir.get().asFile',
      'directory.mkdirs()',
      'def files = javaFiles()*.absolutePath',
      "new File(directory, 'format-files.txt').text = files.size().toString()",
      'def job = [',
      'java     : project.ext.nitpickerFormatterJava(),',
      "jvmArgs  : ['api', 'file', 'parser', 'tree', 'util', 'code'].collect {",
      '"--add-exports=jdk.compiler/com.sun.tools.javac.${it}=ALL-UNNAMED".toString()',
      '},',
      'classpath: configurations.nitpickerFormat.files*.absolutePath,',
      'mainClass: formatterMain,',
      'cwd      : projectDir.absolutePath,',
      ']',
      "def leading = ['--dry-run'] + ([aosp: ['--aosp'], palantir: ['--palantir']][javaStyle] ?: []) +",
      'javaFormatterFlags',
      "def pinnedVersion = javaStyle == 'palantir' ? pinned.palantirJavaFormat : pinned.googleJavaFormat",
      'def version = (javaFormatterVersion ?: pinnedVersion).toString()',
      "def enginePlan = new File(temporaryDir, 'java-format-engine-plan.json')",
      "def engineAnswer = new File(temporaryDir, 'java-format-engine-answer.json')",
      'def engineFormats = engineFormatter.versions[javaStyle]?.contains(version)',
      "// The formatter runs on a Gradle worker, so the project's other tool tasks run meanwhile.",
      'toolHost.inWorker(task) { ExecOperations exec ->',
      'def answer = [unformatted: [], left: files]',
      'if (engineFormats) {',
      'try {',
      'engineAnswer.delete()',
      'enginePlan.setText(groovy.json.JsonOutput.toJson([',
      'answer : engineAnswer.absolutePath,',
      'style  : javaStyle,',
      'version: version,',
      'flags  : javaFormatterFlags,',
      'java   : job.java,',
      'files  : files,',
      "]), 'UTF-8')",
      "writeRules('java-format-engine', enginePlan)",
      "answer = new groovy.json.JsonSlurper().parse(engineAnswer, 'UTF-8')",
      '} catch (Exception error) {',
      'answer = [unformatted: [], left: files, reason: error.message]',
      '}',
      'if (answer.reason != null) {',
      "logger.warn('nitpicker: the engine did not check the Java format, ' +",
      '"${formatterName} does: ${answer.reason}")',
      '}',
      '}',
      `def unformatted = answer.unformatted.collect { "\${it}\\n" }.join('')`,
      'def result = answer.left.isEmpty()',
      "? ([status: 0, stdout: '', stderr: ''])",
      ': toolHost.javaExec(project, exec, job + [args: leading + answer.left])',
      "new File(directory, 'format.txt').setText(unformatted + result.stdout, 'UTF-8')",
      "def errors = new File(directory, 'format-errors.txt')",
      'checkFormatExit(errors, answer.left as Set, result.status, result.stderr)',
      '}',
      '}',
      '}',
    ]);
  });

  it('checks the same hand-written main and test Java files before and during formatting', () => {
    expect(blockStartingWith('def javaFiles = {')).toEqual([
      'def javaFiles = {',
      '(lintedMainDirs() + lintedTestDirs()).findAll { it.exists() }',
      ".collectMany { directory -> fileTree(directory) { include '**/*.java' }.files }.unique().sort()",
      '}',
    ]);
  });

  it('writes an empty format report when no formatter runs, and when the formatter did not run', () => {
    expect(blockStartingWith('if (!javaFormatterRuns || !formatReport.exists()) {')).toEqual([
      'if (!javaFormatterRuns || !formatReport.exists()) {',
      "formatReport.text = ''",
      '}',
    ]);
  });

  it('reads the Checkstyle suppressions of the style, and a fresh config when the style changes', () => {
    expect(linesContaining("inputs.property('java")).toEqual([
      "inputs.property('javaStyle', javaStyle)",
      "inputs.property('javaIndentation', javaIndentation)",
    ]);
    expect(linesContaining('checkstyle-suppressions')).toEqual([
      "def checkstyleSuppressions = new File(initScriptDir, [none: 'checkstyle-suppressions-unformatted.xml',",
      "spring: 'checkstyle-suppressions-spring.xml'][javaStyle] ?: 'checkstyle-suppressions.xml')",
    ]);
  });

  it('has the shared config writer add the unused import check and the measured indentation', () => {
    expect(linesContaining('javaStyle: javaStyle')).toEqual(['javaStyle: javaStyle,']);
    expect(linesContaining('indentation: javaIndentation')).toEqual([
      'indentation: javaIndentation,',
    ]);
    expect(linesContaining('projectWins: projectCheckstyleWins')).toEqual([
      'projectWins: projectCheckstyleWins,',
    ]);
    expect(linesContaining("writeRules('checkstyle-config', plan)")).toEqual([
      "writeRules('checkstyle-config', plan)",
    ]);
  });

  it('pins the retry count of the test-retry and Develocity extensions from the head settings', () => {
    expect(linesContaining('nitpicker.tests.settings')).toHaveLength(1);
    expect(linesContaining('def maxRetries =')).toEqual([
      'def maxRetries = testRetrySettings().maxRetries ?: 0',
    ]);
    expect(linesContaining('retry.maxRetries = maxRetries')).toHaveLength(1);
    expect(linesContaining('.each(pinTestRetries)')).toHaveLength(1);
  });
});
