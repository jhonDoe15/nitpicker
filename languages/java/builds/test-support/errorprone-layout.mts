import { mkdirSync, writeFileSync } from 'node:fs';
import path from 'node:path';

const DEMO_SOURCE = 'package demo;\nclass A {\n\tvoid run() { System.out.println(); }\n}\n';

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
