import { describe, expect, it } from 'vitest';
import { readKotlinSourceFindings } from '../kotlin-scan.mts';
import { useTempProjects } from '../../rules/test-support/temp-projects.mts';

const { projectWith } = useTempProjects('nitpicker-kotlin-templates-');

function rulesIn(body: string): string[] {
  const text = `package demo\n\nimport java.net.*\n\nclass Shop {\n    fun f(id: String, xs: List<Foo>, x: Any, future: CompletableFuture<String>, process: Process) {\n        ${body}\n    }\n}\n`;
  const root = projectWith({ 'src/main/kotlin/demo/Shop.kt': text });
  return readKotlinSourceFindings(root, { kotlinSourceRoots: ['src/main/kotlin'] }).map(
    ({ rule, location }) => `${rule}:${String(location.line)}`,
  );
}

describe('source rules on code inside a string template', () => {
  it.each([
    ['WeakHash', 'MessageDigest.getInstance("MD5")'],
    ['WeakHash', 'DigestUtils.md5Hex(id)'],
    ['SqlStringBuilding', 'db.query("select * from t where a = $id")'],
    ['SqlStringBuilding', 'db.query("select * from t where a = " + id)'],
    ['SqlStringBuilding', 'db.query("select * from t where a = %s".format(id))'],
    ['TlsVerificationOff', 'client.with(NoopHostnameVerifier.INSTANCE)'],
    ['HttpWithoutTimeout', 'RestTemplate().getForObject(id)'],
    ['HttpWithoutTimeout', 'HttpRequest.newBuilder(uri).build()'],
    ['HttpWithoutTimeout', 'URL(id).readText()'],
    ['UnsafeDeserialization', 'XMLDecoder(input).readObject()'],
    ['ShellCommand', 'ProcessBuilder("sh", "-c", id)'],
    ['DefaultTimeZone', 'ZoneId.systemDefault()'],
    ['UnsafeCastOperator', '(x as Foo).name'],
    ['UnboundedWait', 'future.get()'],
    ['ProcessWaitWithoutTimeout', 'process.waitFor()'],
    ['SortForExtreme', 'xs.sorted().first()'],
    ['PairSplitDropsRest', 'id.split("=")[1]'],
    ['UnclosedInlineResource', 'FileInputStream(id).read()'],
    ['UriCreateDynamic', 'URI(id).host'],
    ['NullMapValue', 'stream.collect(Collectors.toMap({ it.a }, { null }))'],
    ['CatchOnlyLogsOrReturnsDefault', 'try { f() } catch (e: Exception) { null }'],
    ['LogStringConcatenation', 'log.info("a" + id)'],
    ['UnquotedRegexValue', 'Regex("a$id").matches(id)'],
    ['StandardStreamOutsideEntryPoint', 'System.out.println(id)'],
  ])('%s reports %s once, as outside one', (rule, call) => {
    const found = [`${rule}:7`];

    expect(rulesIn(`f(${call})`)).toEqual(found);
    expect(rulesIn(`f("v \${${call}} w")`)).toEqual(found);
    expect(rulesIn(`f("""v \${${call}} w""")`)).toEqual(found);
  });

  it.each([
    ['the text around the expressions', 'f("ZoneId.systemDefault() ${id} x as Foo, URI(id)")'],
    ['two expressions of one string side by side', 'f("${id}${-id} ${id == a}${id == a}")'],
    [
      'a caught exception used inside a template',
      'try { f() } catch (e: Exception) { "failed: ${e.message}" }',
    ],
  ])('reports nothing for %s', (_case, body) => {
    expect(rulesIn(body)).toEqual([]);
  });

  it.each(['Regex("a${id + 1}")', 'Regex("""^${n + 1}$""")', 'Pattern.compile("a${id + 1}b")'])(
    'keeps a string whole when an expression inside it adds: %s',
    (call) => {
      expect(rulesIn(`f(${call})`)).toEqual(['UnquotedRegexValue:7']);
    },
  );

  it('reports a statement built from nested fragments once', () => {
    expect(
      rulesIn('db.query("select * from t ${if (ok) "where a = $id" else "where b = $id"}")'),
    ).toEqual(['SqlStringBuilding:7']);
  });
});
