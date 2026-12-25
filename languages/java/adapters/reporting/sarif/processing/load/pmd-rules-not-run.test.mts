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

  it('gives the last marked cause when PMD counts several validation errors', () => {
    const log = [
      `[main] ERROR ${CLI} - Error at two.xml:1:187`,
      "   ^^^^^^^^^ Cannot set non-existent property 'nope' on rule CyclomaticComplexity",
      '',
      `[main] ERROR ${CLI} - Error at two.xml:1:117`,
      '   ^^^^^ Error while parsing rule reference',
      ': Error at two.xml:1:187',
      "   ^^^^^^^^^ Cannot set non-existent property 'nope' on rule CyclomaticComplexity",
      '',
      `[main] ERROR ${CLI} - Cannot load ruleset two.xml: 2 XML validation errors occurred`,
    ].join('\n');

    expect(pmdRulesNotRun(log).map(({ message }) => message)).toEqual([
      "PMD did not load the ruleset two.xml, so none of its rules ran: Cannot set non-existent property 'nope' on rule CyclomaticComplexity",
    ]);
  });

  it('gives the marked cause of XML PMD cannot parse, without the path it is at', () => {
    const at = 'Error (XML parsing) at file:///work/rules/garbage.xml:1:1';
    const marked = [' 1| not xml', '    ^ Content is not allowed in prolog.'];
    const log = [
      `[main] ERROR ${CLI} - ${at}`,
      ...marked,
      ': Content is not allowed in prolog.',
      `[main] ERROR ${CLI} - Cannot load ruleset garbage.xml: ${at}`,
      ...marked,
    ].join('\n');

    expect(pmdRulesNotRun(log).map(({ message }) => message)).toEqual([
      'PMD did not load the ruleset garbage.xml, so none of its rules ran: Content is not allowed in prolog.',
    ]);
  });

  it('keeps what PMD says of a ruleset when it marked no cause', () => {
    const log = `[main] ERROR ${CLI} - Cannot load ruleset two.xml: 2 XML validation errors occurred`;

    expect(pmdRulesNotRun(log).map(({ message }) => message)).toEqual([
      'PMD did not load the ruleset two.xml, so none of its rules ran: 2 XML validation errors occurred',
    ]);
  });

  it('ignores the same words in the source PMD prints for a crashed rule', () => {
    const log = [
      `[main] WARN net.sourceforge.pmd.lang.rule.internal.RuleApplicator - Exception applying rule X on file B.java, continuing with next rule`,
      '\t[7:Rule applied on node=class B {',
      '  String a = "Cannot load ruleset team.xml: gone";',
      '  String b = "Removed misconfigured rule: Fake cause: none";',
      '  String c = "Exception while initializing rule Fake, the rule will not be run: none";',
      '}]',
    ].join('\n');

    expect(pmdRulesNotRun(log)).toEqual([]);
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
