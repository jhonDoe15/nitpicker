import { appendFileSync } from 'node:fs';
import path from 'node:path';
import { fixWorkingTree } from '../../run-fix.mts';
import { javaFixOptions } from '../../../../languages/java/fix/test-support/fix-options.mts';
import { fakeJvmTools } from '../../../../languages/java/fix/test-support/fake-jvm-tools.mts';
import { loadLanguages } from '../../../languages/language-table.mts';
import type { FixInvocation } from '../../typed/fix-types.mts';

const [root = '', cacheHome = '', moment = '', edit = ''] = process.argv.slice(2) as string[];

await loadLanguages(['java']);

const tools = fakeJvmTools();

function interrupt(at: string): void {
  if (at === moment) {
    if (edit !== '') {
      appendFileSync(path.join(root, 'src/main/java/demo/A.java'), edit);
    }
    process.kill(process.pid, 'SIGINT');
  }
}

await fixWorkingTree(
  javaFixOptions({
    root,
    executeFixCommand: (invocation: FixInvocation) => {
      interrupt(invocation.operation ?? '');
      return tools.executeFixCommand(invocation);
    },
    headPolicy: { exclude: [], conventions: { 'java.formatter': 'google' } },
    config: { preset: 'java' },
    analyzeFixes: () => {
      interrupt('verification');
      return Promise.resolve({ findings: [] });
    },
    recipes: [
      {
        id: 'rename',
        presets: ['java'],
        scope: 'file',
        safety: 'safe',
        rules: [{ tool: 'pmd', rule: 'UnusedImports' }],
        plan: ({ read }: { read: (name: string) => string }) => {
          const path = 'src/main/java/demo/A.java';
          return {
            fixes: read(path).includes('class  A')
              ? [
                  {
                    finding: { tool: 'pmd', rule: 'UnusedImports', path, line: 1 },
                    edits: [{ type: 'write', path, text: 'package demo;\nclass  B {}\n' }],
                  },
                ]
              : [],
          };
        },
      },
    ],
    cacheHome,
  }),
);
process.stdout.write('finished\n');
