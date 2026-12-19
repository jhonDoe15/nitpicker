import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { fieldOf, listOf, parseJson } from '../../../../shared/values/readers.mts';
import { ENGINE_REPORT } from '../errorprone/engine-diagnostics.mts';
import type { ErrorProneEnginePlan } from '../errorprone/errorprone-engine.mts';

const DEMO_SOURCE = 'package demo;\nclass A {\n\tvoid run() { System.out.println(); }\n}\n';

export type Sets = {
  readonly root: string;
  readonly plan: ErrorProneEnginePlan;
  readonly source: string;
};

export function errorProneLayout(root: string): {
  readonly reportDir: string;
  readonly javaHome: string;
  readonly header: readonly string[];
} {
  const reportDir = path.join(root, 'report');
  const javaHome = path.join(root, 'jdk');
  const own = path.join(root, 'classes');
  for (const directory of [reportDir, path.join(javaHome, 'jmods'), path.join(own, 'demo')]) {
    mkdirSync(directory, { recursive: true });
  }
  writeFileSync(path.join(own, 'demo/A.class'), '');
  const header = ['-classpath', '/lib.jar', '-processorpath', '', `--own-classes=${own}`];
  return { reportDir, javaHome, header: [...header, '--release=17'] };
}

export function writeDemoSources(files: readonly string[]): void {
  for (const file of files) {
    mkdirSync(path.dirname(file), { recursive: true });
    writeFileSync(file, DEMO_SOURCE);
  }
}

/** One project in `root` with a source file and an arguments file per named source set. */
export function setsIn(root: string, names: readonly string[]): Sets {
  const reportDir = path.join(root, 'report');
  const javaHome = path.join(root, 'jdk');
  const source = path.join(root, 'src/demo/A.java');
  for (const directory of [reportDir, path.join(javaHome, 'jmods')]) {
    mkdirSync(directory, { recursive: true });
  }
  writeDemoSources([source]);
  const argumentFiles = names.map((name) => path.join(reportDir, `${name}.args`));
  for (const file of argumentFiles) {
    writeFileSync(
      file,
      ['-classpath', '/lib.jar', '--release=17', '--sources', source, ''].join('\n'),
    );
  }
  return { root, plan: { reportDir, argumentFiles, javaHome }, source };
}

/** The messages of the rows the engine step wrote. */
export function messagesOf({ reportDir }: ErrorProneEnginePlan): unknown[] {
  return listOf(parseJson(readFileSync(path.join(reportDir, ENGINE_REPORT), 'utf8'))).map((row) =>
    fieldOf(row, 'message'),
  );
}

/** Each set's name and plan kind, as the engine step recorded them. */
export function recordsOf({ reportDir }: ErrorProneEnginePlan): (readonly [unknown, unknown])[] {
  const records = parseJson(readFileSync(path.join(reportDir, 'errorprone-plan.json'), 'utf8'));
  return listOf(records).map(
    (record) => [fieldOf(record, 'set'), fieldOf(record, 'plan')] as const,
  );
}
