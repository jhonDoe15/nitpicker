import path from 'node:path';
import { afterEach, describe, expect, it } from 'vitest';
import { readForbiddenApiFindings } from '../forbidden-apis.mts';
import { createGuardProjects } from '../test-support/guard-project.mts';
import { PACING_NOTE, THREAD_FILE, noteOf } from '../test-support/thread-source.mts';
import { threadNote } from './thread-rank.mts';

describe('threadNote without a place', () => {
  const worker = ['  Work() {', '    worker.start(); // here', '  }'];
  const use = { signature: 's', rule: 'new-thread', text: 't', className: 'c', fileName: 'W.java' };

  it('leaves other rules, other languages, missing sources and lines without the call', () => {
    expect(noteOf('runtime-exec', worker)).toBeUndefined();
    expect(noteOf('new-thread', worker, 'src/main/kotlin/demo/Work.kt')).toBeUndefined();
    expect(threadNote({ ...use, file: THREAD_FILE, line: 1 }, () => undefined)).toBeUndefined();
    expect(noteOf('thread-sleep', worker)).toBeUndefined();
    expect(threadNote({ ...use, file: THREAD_FILE }, () => 'x')).toBeUndefined();
  });
});

describe('readForbiddenApiFindings with ranked thread uses', () => {
  const guardProjects = createGuardProjects();
  afterEach(() => {
    guardProjects.remove();
  });

  it('reports startup threads and pacing sleeps as notes, per-event threads as failures', () => {
    const report = [
      ['java.lang.Thread#start() [new-thread: Do not start threads.]', 5],
      ['java.lang.Thread#sleep(**) [thread-sleep: Do not sleep.]', 10],
      ['java.lang.Thread#start() [new-thread: Do not start threads.]', 14],
    ].flatMap(([found, line]) => [
      `ERROR: Forbidden method invocation: ${String(found)}`,
      `ERROR:   in demo.Work (Work.java:${String(line)})`,
    ]);
    const root = guardProjects.project({
      'src/main/java/demo/Work.java': [
        'package demo;',
        '',
        'class Work {',
        '  static {',
        '    worker.start();',
        '  }',
        '  @Override',
        '  public void run() {',
        '    while (!stopped) {',
        '      Thread.sleep(interval);',
        '    }',
        '  }',
        '  void onEvent(Event e) {',
        '    new Thread(() -> handle(e)).start();',
        '  }',
        '}',
      ].join('\n'),
      'reports/forbidden-apis.txt': report.join('\n'),
    });

    const findings = readForbiddenApiFindings(path.join(root, 'reports'), {
      locate: (packageDirectory, fileName) => `src/main/java/${packageDirectory}/${fileName}`,
      projectRoot: root,
    });

    expect(findings.map(({ classification, message }) => [classification, message])).toEqual([
      [
        'descriptive',
        'Do not start threads. Found: Thread.start. ' +
          'Started once at startup, so this is a note, not a failure.',
      ],
      ['descriptive', `Do not sleep. Found: Thread.sleep. ${PACING_NOTE}`],
      ['enforceable', 'Do not start threads. Found: Thread.start.'],
    ]);
  });
});
