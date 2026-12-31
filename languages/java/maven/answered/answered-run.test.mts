import { existsSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { zipOf } from '../../../../shared/test-support/archives/zip-writer.mts';
import { useTempProjects } from '../../../../shared/test-support/temp-projects.mts';
import { fieldOf, listOf, parseJson, textOf, textsOf } from '../../../../shared/values/readers.mts';
import { buildFindings } from '../../adapters/collect/build-findings.mts';
import { spawnResult } from '../../adapters/test-support/spawn-result.mts';
import type { JavaSpawn } from '../../adapters/typed/java-values.mts';
import {
  answerFiles,
  answeredModuleFields,
} from '../../builds/gradle-answer/test-support/gradle-files.mts';
import { writeTree } from '../../builds/gradle-answer/test-support/write-tree.mts';
import { GOOGLE_CHECKS } from '../../builds/checkstyle/test-support/google-checks.mts';
import { wantedTools } from '../../builds/gradle-answer/own-runner.mts';
import { readPinnedTools } from '../../catalog/java-build.mts';

const projectWith = useTempProjects('nitpicker-answered-run-');
const ANSWER = '-Pnitpicker.answer=';
const SETS = ['main', 'test'].map((name) => ({ name, sources: [], processorOutput: null }));

function gradleAnswering(
  files: Readonly<Record<string, string>>,
  tool: JavaSpawn | undefined,
): JavaSpawn {
  return (command, args, options) => {
    if (args.includes('-version')) {
      return spawnResult({ status: 0, stdout: '', stderr: 'openjdk version "21.0.5" 2024-10-15' });
    }
    const input = fieldOf(options, 'input');
    const asked = input === undefined ? args : textsOf(fieldOf(parseJson(textOf(input)), 'args'));
    if (input === undefined && tool !== undefined && !asked.some((a) => a.startsWith(ANSWER))) {
      return tool(command, args, options);
    }
    const folder = asked.find((argument) => argument.startsWith(ANSWER))?.slice(ANSWER.length);
    if (folder === undefined) {
      return spawnResult({ status: 1, stdout: '', stderr: 'only the question is answered' });
    }
    writeTree(folder, files);
    return spawnResult({
      status: 0,
      stdout: JSON.stringify({ status: 0, stdout: '', stderr: '' }),
      stderr: '',
    });
  };
}

function checked(
  root: string,
  modules: Readonly<Record<string, unknown>>,
  policy: Readonly<Record<string, unknown>> = {},
  tool?: JavaSpawn,
) {
  const jar = path.join(root, `checkstyle-${textOf(readPinnedTools()['checkstyle'])}.jar`);
  writeFileSync(jar, zipOf({ 'google_checks.xml': GOOGLE_CHECKS }));
  const tools = Object.fromEntries(Object.keys(wantedTools({})).map((name) => [name, [jar]]));
  return buildFindings(root, {
    gradle: 'gradle',
    environment: { NITPICKER_JAVA_RUNNER: 'own', NITPICKER_ENGINE: 'off' },
    policy: { preset: 'java', quick: true, ...policy },
    spawn: gradleAnswering(answerFiles(modules, tools), tool),
  });
}

describe('a Gradle project checked by the own runner', () => {
  it('starts nothing but the question for modules without code, and leaves no reports', () => {
    const root = projectWith({ 'settings.gradle': "include 'a', 'b'", 'a/x': '', 'b/x': '' });
    const module = (name: string) =>
      answeredModuleFields(path.join(root, name), { name, sets: SETS });

    const report = checked(root, { a: module('a'), b: module('b') });

    expect(report.testsFailures).toEqual([]);
    expect(report.notAffected).toEqual([]);
    expect(['.', 'a', 'b'].filter((at) => existsSync(path.join(root, at, 'target')))).toEqual([]);
  });

  it('checks the head of a comparison too', () => {
    const root = projectWith({ 'settings.gradle': '' });
    const fields = answeredModuleFields(root, { name: 'root', sets: SETS });
    const policy = { snapshot: 'head', baselineRoot: root };

    expect(checked(root, { root: fields }, policy).testsFailures).toEqual([]);
  });

  it('goes to the Gradle tasks when the answer cannot be used', () => {
    const root = projectWith({ 'settings.gradle': '' });

    expect(() => checked(root, { root: { version: 2 } })).toThrow('only the question is answered');
  });

  it('reads the failing tests of a full run from the folders Gradle named', () => {
    const root = projectWith({
      'settings.gradle': '',
      'results/TEST-demo.ATest.xml':
        '<testsuite name="demo.ATest"><testcase name="fails" classname="demo.ATest">' +
        '<failure message="no">no</failure></testcase></testsuite>',
      'archunit/TEST-demo.LayerArchTest.xml':
        '<testsuite name="demo.LayerArchTest"><testcase name="rule" classname="demo.LayerArchTest"/></testsuite>',
    });
    const fields = answeredModuleFields(root, {
      name: 'root',
      sets: [...SETS, { name: 'jmh', sources: [], processorOutput: null, ran: false }],
      tests: {
        includes: '**/*ArchTest.class',
        results: [path.join(root, 'results')],
        tasks: [{ name: 'test', results: path.join(root, 'results'), execution: null }],
        archunit: [path.join(root, 'archunit')],
      },
    });

    const report = checked(root, { root: fields }, { quick: false, mutationOff: true });

    expect(listOf(report.testsFailures).map((failure) => fieldOf(failure, 'tests'))).toEqual([
      ['demo.ATest.fails: no'],
    ]);
  });

  it('reports the modules a change leaves alone as not affected, and reads passing tests', () => {
    const root = projectWith({
      'settings.gradle': "include 'a'",
      'a/x': '',
      'results/TEST-demo.ATest.xml':
        '<testsuite name="demo.ATest"><testcase name="passes" classname="demo.ATest"/></testsuite>',
    });
    const tests = {
      tasks: [{ name: 'test', results: path.join(root, 'results') }],
      archunit: [],
    };
    const module = (at: string, name: string, unaffected: boolean) =>
      answeredModuleFields(path.join(root, at), { name, sets: SETS, unaffected, tests });
    const modules = {
      root: module('.', 'root', true),
      a: module('a', 'a', true),
      b: module('b', 'b', false),
    };

    const report = checked(root, modules, { quick: false, mutationOff: true });

    expect([report.testsFailures, report.notAffected]).toEqual([[], ['a', '.']]);
  });
});
