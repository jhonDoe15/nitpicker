import { mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterEach, describe, expect, it } from 'vitest';
import { PMD_LOG } from '../pmd-rule-crashes.mts';
import { pmdLogRulesNotRun, pmdRulesNotRun } from './pmd-rules-not-run.mts';

const CLI = 'net.sourceforge.pmd.cli';
const directories: string[] = [];

afterEach(() => {
  for (const directory of directories.splice(0))
    rmSync(directory, { recursive: true, force: true });
});

function refused(rule: string): string {
  return [
    `[main] ERROR ${CLI} - Exception while initializing rule ${rule}, the rule will not be run: net.sf.saxon.trans.XPathException: Namespace prefix 'x' has not been declared`,
    'Exception Context:',
    '\t[1:Kind=Static error]',
  ].join('\n');
}

const INVALID_RULESET = [
  `[main] ERROR ${CLI} - Error at /work/rules/team.xml:1:333`,
  ' 1| <ruleset name="team">',
  "          ^^^^^^^^^ Cannot set non-existent property 'nope' on rule BadProp",
  '',
  `[main] ERROR ${CLI} - Cannot load ruleset /work/rules/team.xml: An XML validation error occurred`,
].join('\r\n');

describe('pmdRulesNotRun', () => {
  it('names a rule PMD refused to initialize, with the reason', () => {
    expect(pmdRulesNotRun(refused('IoCallInLoop'))).toEqual([
      expect.objectContaining({
        tool: 'pmd',
        rule: 'rule-not-run',
        path: '.',
        identity: 'rule-not-run:IoCallInLoop',
        classification: 'descriptive',
        message:
          "PMD did not run the rule IoCallInLoop, so this report has no findings from it: Namespace prefix 'x' has not been declared",
      }),
    ]);
  });

  it('names a rule PMD removed as misconfigured', () => {
    const log = `[main] WARN ${CLI} - Removed misconfigured rule: Empty cause: Missing XPath expression`;

    expect(pmdRulesNotRun(log).map(({ message }) => message)).toEqual([
      'PMD did not run the rule Empty, so this report has no findings from it: Missing XPath expression',
    ]);
  });

  it('names a ruleset PMD rejected, without its folder', () => {
    expect(pmdRulesNotRun(INVALID_RULESET)).toEqual([
      expect.objectContaining({
        identity: 'rule-not-run:ruleset:team.xml',
        message:
          "PMD did not load the ruleset team.xml, so none of its rules ran: Cannot set non-existent property 'nope' on rule BadProp",
      }),
    ]);
  });

  it('keeps the reason PMD gives for a ruleset it cannot find', () => {
    const log = `[main] ERROR ${CLI} - Cannot load ruleset gone.xml: Cannot resolve rule/ruleset reference 'gone.xml'.`;

    expect(pmdRulesNotRun(log).map(({ message }) => message)).toEqual([
      "PMD did not load the ruleset gone.xml, so none of its rules ran: Cannot resolve rule/ruleset reference 'gone.xml'.",
    ]);
  });

  it('notes a rule once however often the log names it', () => {
    const log = [refused('One'), refused('One'), refused('Two')].join('\n');

    expect(pmdRulesNotRun(log).map(({ identity }) => identity)).toEqual([
      'rule-not-run:One',
      'rule-not-run:Two',
    ]);
  });

  it('says nothing about a log with no refused rule', () => {
    const log = `[main] WARN ${CLI} - Exception applying rule CloseResource on file A.java, continuing with next rule`;

    expect(pmdRulesNotRun(log)).toEqual([]);
  });

  it('reads the log a build keeps beside its PMD report', () => {
    const reportRoot = mkdtempSync(path.join(tmpdir(), 'nitpicker-not-run-'));
    directories.push(reportRoot);
    writeFileSync(path.join(reportRoot, PMD_LOG), refused('Kept'));

    expect(pmdLogRulesNotRun(reportRoot).map(({ identity }) => identity)).toEqual([
      'rule-not-run:Kept',
    ]);
  });
});
