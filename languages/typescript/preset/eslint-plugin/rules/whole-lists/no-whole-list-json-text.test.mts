import { typescriptRuleTester } from '../../test-support/rule-tester.mts';
import { rule } from './no-whole-list-json-text.mts';

const tester = typescriptRuleTester();
const FS = "import { readFileSync, writeFileSync, appendFileSync } from 'node:fs';";

function write(code: string) {
  return { code: `${FS} ${code}`, errors: [{ messageId: 'wholeWrite' }] };
}

function read(code: string) {
  return { code: `${FS} ${code}`, errors: [{ messageId: 'wholeRead' }] };
}

tester.run('no-whole-list-json-text', rule, {
  valid: [
    'export function f(files: string[], out: Stream) { const shownFiles = files.slice(0, 50); out.write(shownFiles.join("\\n")); }',
    'import { MAX } from "./limits"; export function f(findings: string[], out: Stream) { const lines = [...findings.slice(0, MAX).map(String), "more"]; out.write(lines.join("\\n")); }',
    `${FS} writeFileSync(out, JSON.stringify(summary));`,
    'import { MAX } from "./limits"; export function f(findings: string[], out: Stream) { const rows = findings.slice(0, MAX); out.write(rows.join("\\n")); }',
    `${FS} writeFileSync(out, JSON.stringify(loaders[i + 1]()));`,
    'export function f(findings: string[], out: Stream) { const rows = findings.slice(0, 50).filter(Boolean); out.write(rows.join("\\n")); }',
    `${FS} writeFileSync(out, JSON.stringify(findings.slice(0, 100)));`,
    `${FS} writeFileSync(out, JSON.stringify({ total: findings.length }));`,
    `${FS} writeFileSync(out, ['a', 'b'].join('\\n'));`,
    `${FS} for (const finding of findings) appendFileSync(out, \`\${JSON.stringify(finding)}\\n\`);`,
    `${FS} const config = JSON.parse(readFileSync('package.json', 'utf8')); use(config.name);`,
    `${FS} const parsed = JSON.parse(text); use(parsed.findings);`,
    `${FS} const lines = []; lines.push('a'); writeFileSync(out, lines.join('\\n'));`,
    `${FS} log(JSON.stringify(findings));`,
    `${FS} export function f(report) { writeFileSync(out, JSON.stringify(report)); }`,
    `${FS} const results = { ok: 1 }; writeFileSync(out, JSON.stringify(results));`,
    `${FS} getWriter()(out, JSON.stringify(findings));`,
    `${FS} const parsed = JSON.parse(); use(parsed.findings);`,
    `${FS} const parsed = JSON.parse(getReader()(file)); use(parsed.findings);`,
    `${FS} use(JSON.parse(readFileSync(file, 'utf8')));`,
    `${FS} const [first] = JSON.parse(readFileSync(file, 'utf8'));`,
    `${FS} const parsed = JSON.parse(readFileSync(file, 'utf8')); use(parsed['findings']);`,
    `${FS} writeFileSync(out, JSON.stringify(loadAll()));`,
    `${FS} writeFileSync(out, JSON.stringify({ ...rest }));`,
    `${FS} const base = [1]; writeFileSync(out, JSON.stringify([...base, ...base]));`,
    `${FS} writeFileSync(out, JSON.stringify([...[...[...[...[...[...[...[...findings]]]]]]]]));`,
  ],
  invalid: [
    write(
      `const rows = findings${'.filter(Boolean)'.repeat(9)}; writeFileSync(out, JSON.stringify(rows));`,
    ),
    {
      code: 'export function f(findings: string[], out: Stream) { const TOTAL = findings.length; const rows = findings.slice(0, TOTAL); out.write(rows.join("\\n")); }',
      errors: [{ messageId: 'wholeWrite' }],
    },
    {
      code: 'export function f(findings: string[], out: Stream, LIMIT = Infinity) { const rows = findings.slice(0, LIMIT); out.write(rows.join("\\n")); }',
      errors: [{ messageId: 'wholeWrite' }],
    },
    {
      code: 'export function f(findings: string[], errors: string[], out: Stream) { const rows = findings.slice(0, 50 - errors.length); out.write(rows.join("\\n")); }',
      errors: [{ messageId: 'wholeWrite' }],
    },
    {
      code: 'export function f(findings: string[], out: Stream) { const rows = findings.slice(1); out.write(rows.join("\\n")); }',
      errors: [{ messageId: 'wholeWrite' }],
    },
    write('writeFileSync(out, JSON.stringify(report.findings));'),
    write('writeFileSync(out, "header\\n" + JSON.stringify(report.findings));'),
    write(`process.stdout.write(\`\${JSON.stringify({ findings })}\\n\`);`),
    write(
      'export function f(results) { writeFileSync(out, JSON.stringify(results, null, 2) + "\\n"); }',
    ),
    write(
      'const lines = []; for (const f of all) lines.push(f.path); writeFileSync(out, lines.join("\\n"));',
    ),
    write('const text = JSON.stringify(allFindings.map(toIssue)); appendFileSync(out, text);'),
    write('stream.write(JSON.stringify([...newFindings, ...oldFindings]));'),
    read("const report = JSON.parse(readFileSync(file, 'utf8')); use(report.findings);"),
    read("const report = JSON.parse(fs.readFileSync(file, 'utf8')); use(report.findings);"),
    read("const { findings } = JSON.parse(readFileSync(file, 'utf8'));"),
    read("export async function f() { return JSON.parse(await readFile(file, 'utf8')).results; }"),
  ],
});
