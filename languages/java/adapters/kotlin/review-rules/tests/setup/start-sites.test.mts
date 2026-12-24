import { describe, expect, it } from 'vitest';
import { present } from '../../../../../../../shared/near-duplicates/tree-sitter/shape-nodes.mts';
import { scanTestFile } from '../discovery/test-units.mts';
import { resolveReceiver } from './receivers.mts';
import { declarationsOf, heavyKind, imports } from './start-kinds.mts';
import { startSites } from './start-sites.mts';

const SERVER_TYPE = 'okhttp3.mockwebserver.MockWebServer';
const HEAD = `import ${SERVER_TYPE}
import org.testcontainers.containers.GenericContainer
val server = MockWebServer()
`;

function sitesIn(statement: string): string[] {
  const scanned = present(scanTestFile(`${HEAD}fun body() {\n    ${statement}\n}\n`));
  return startSites(scanned).map(({ name }) => name);
}

describe('Kotlin start calls and what they start', () => {
  it.each([
    { statement: 'server.start()', sites: ['server'] },
    { statement: 'this.server.start()', sites: ['server'] },
    { statement: 'server!!.start()', sites: ['server'] },
    { statement: 'GenericContainer<Nothing>("redis").start()', sites: ['GenericContainer'] },
    { statement: 'GenericContainer<List<Int>>("redis").start()', sites: ['GenericContainer'] },
    { statement: 'MockWebServer()?.noop().start()', sites: ['MockWebServer'] },
    { statement: 'server?.apply { start() }', sites: ['server'] },
    { statement: 'unknown.start()', sites: [] },
    { statement: 'other.server.start()', sites: [] },
    { statement: 'broken).start()', sites: [] },
    { statement: 'Nothing>().start()', sites: [] },
    { statement: `MockWebServer()${'.step()'.repeat(25)}.start()`, sites: [] },
    { statement: 'start()', sites: [] },
    { statement: 'run { start() }', sites: [] },
    { statement: 'fun start() = Unit', sites: [] },
  ])('finds the start in $statement', ({ statement, sites }) => {
    expect(sitesIn(statement)).toEqual(sites);
  });

  it('finds no start before the first character', () => {
    expect(startSites(present(scanTestFile('.start()')))).toEqual([]);
  });

  it('reads a type by its full name or through a star import', () => {
    const scanned = present(
      scanTestFile(`import okhttp3.mockwebserver.*
import org.testcontainers.containers.*
`),
    );

    expect(heavyKind(scanned, SERVER_TYPE)).toBe('reused');
    expect(heavyKind(scanned, 'MockWebServer')).toBe('reused');
    expect(heavyKind(scanned, 'GenericContainer')).toBe('reused');
    expect(heavyKind(scanned, 'Unknown')).toBeUndefined();
    expect(imports(scanned, 'okhttp3.mockwebserver.MockWebServer')).toBe(true);
  });

  it('reads an HTTP server factory as a server', () => {
    const scanned = present(
      scanTestFile('import com.sun.net.httpserver.HttpServer\nval web = HttpServer.create()\n'),
    );

    expect(declarationsOf(scanned).map(({ name, kind }) => ({ name, kind }))).toEqual([
      { name: 'web', kind: 'reused' },
    ]);
  });

  it('resolves no receiver that only another class declares', () => {
    const scanned = present(
      scanTestFile(`import ${SERVER_TYPE}
class First {
    val local = MockWebServer()
}
class Second {
    fun runs() = local.start()
}
`),
    );
    const site = present(startSites(scanned)[0]);

    expect(resolveReceiver(scanned, site, { start: site.offset - 1, end: site.offset })).toEqual(
      undefined,
    );
  });
});
