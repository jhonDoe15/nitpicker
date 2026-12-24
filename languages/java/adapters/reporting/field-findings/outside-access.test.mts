import { writeFileSync } from 'node:fs';
import path from 'node:path';
import { afterEach, describe, expect, it } from 'vitest';
import { fieldOf, listOf } from '../../../../../shared/values/readers.mts';
import { writeFiles } from '../../../../../core/diff/git/test-support/fixture-files.mts';
import { useGitFixtures } from '../../../../../core/diff/git/test-support/git-repository.mts';
import messages from '../../../messages/spotbugs.json' with { type: 'json' };
import { readJavaFindings } from '../java-reports.mts';
import {
  projectWithReports,
  removeTemporaryReportProjects,
} from '../__tests__/java-report-project.mts';
import { readingFrom, rootReports } from '../../test-support/report-base.mts';
import { withoutOutsideAccess } from './outside-access.mts';

const { temporaryRoot } = useGitFixtures();
const ROOTS = ['src/main/java'];
const UNREAD = 'URF_UNREAD_PUBLIC_OR_PROTECTED_FIELD';
const UNWRITTEN = 'UWF_UNWRITTEN_PUBLIC_OR_PROTECTED_FIELD';
const ENTRY_SETS = 'DMI_ENTRY_SETS_MAY_REUSE_ENTRY_OBJECTS';

function result(ruleId: string, field: string, file = 'Use.java', line = 1) {
  return {
    ruleId,
    message: { arguments: [field] },
    locations: [
      {
        physicalLocation: {
          artifactLocation: { uri: `src/main/java/${file}` },
          region: { startLine: line },
        },
      },
    ],
  };
}

function remaining(
  files: Readonly<Record<string, string>>,
  found: readonly object[],
  published = false,
): number {
  const root = temporaryRoot('outside-access-');
  writeFiles(
    root,
    Object.fromEntries(
      Object.entries(files).map(([name, text]) => [`src/main/java/${name}`, text]),
    ),
  );
  const log = withoutOutsideAccess(
    { runs: [{ results: found }] },
    { projectRoot: root, sourceRoots: ROOTS, published },
  );
  return listOf(fieldOf(listOf(fieldOf(log, 'runs'))[0], 'results')).length;
}

const EVENT = 'public class Event {\n  public String source;\n}\n';
const HIDDEN = 'class Hidden {\n  public static class In {\n    public String source;\n  }\n}\n';

describe('public fields reached from outside the module', () => {
  const files = { 'demo/Event.java': EVENT, 'demo/Hidden.java': HIDDEN };
  const found = [
    result(UNREAD, 'demo.Event.source'),
    result(UNWRITTEN, 'demo.Event.source'),
    result(UNREAD, 'demo.Hidden$In.source'),
  ];

  it('keeps them in a module nobody depends on', () => {
    expect(remaining(files, found)).toBe(3);
  });

  it('drops those of public classes in a published library', () => {
    expect(remaining(files, found, true)).toBe(1);
  });

  it.each([
    'new Gson().toJson(new Event());',
    'Event event = make();\n    mapper.writeValueAsString(event);',
    'mapper.writeValue(out, List.of(new Event()));',
    'mapper.readValue(json, Event.class);',
    'List<Event> events = all();\n    mapper.writeValueAsString(events);',
    'var event = new Event();\n    gson.toJson(event);',
    'gson.toJson(Event.of(json));',
    'gson.toJson(flag ? this.event : null);\n    Event event;',
    'gson.toJson(thisEvent);\n    Event thisEvent;',
    'gson.toJson(a_b1);\n    Event a_b1;',
    'gson.toJson(event , other.name());\n    Event event;',
  ])('drops the unread fields of a serialised model: %s', (usage) => {
    const use = `class Use {\n  void run() {\n    ${usage}\n  }\n}\n`;

    expect(remaining({ ...files, 'Use.java': use }, [found[0] ?? {}, found[2] ?? {}])).toBe(1);
  });

  it.each([
    '@RestController\nclass Api {\n  @GetMapping("/e")\n  Event one() {\n    return null;\n  }\n}\n',
    '@RestController\nclass Api {\n' +
      '  @PostMapping\n  public ResponseEntity<List<Event>> all() {\n    return null;\n  }\n}\n',
    '@Controller\nclass Api {\n  @RequestMapping("/e")\n  @ResponseBody\n  Event one() {\n    return null;\n  }\n}\n',
    '@RestController\n@CrossOrigin(origins = {"x"})\nclass Api {\n' +
      '  @GetMapping\n  Event one() {\n    return null;\n  }\n}\n',
    '@ResponseBody\nclass Api {\n  @GetMapping\n  Event one() {\n    return null;\n  }\n}\n',
  ])('drops the unread fields of a model a request handler returns: %s', (api) => {
    expect(remaining({ ...files, 'Api.java': api }, [found[0] ?? {}])).toBe(0);
  });

  it.each([
    '@Controller\nclass Api {\n  @GetMapping("/e")\n  Event view() {\n    return null;\n  }\n}\n',
    '@RestController\nclass Api {\n  Event helper() {\n    return null;\n  }\n}\n',
    '@RestController\nclass Api {\n  @PostMapping\n  void save(Event event) {}\n}\n',
    '@RestController\nclass Api {\n  @PostMapping\n  void save (Event event) {}\n}\n',
  ])('keeps them when no response holds the model: %s', (api) => {
    expect(remaining({ ...files, 'Api.java': api }, [found[0] ?? {}])).toBe(1);
  });
});

function entries(assignment: string, declaration = 'private Map<String, String> tags') {
  return `class Use {\n  ${declaration} = new HashMap<>();\n  void set(Map<String, String> given) {\n    ${assignment}\n  }\n  Object copy() {\n    return new HashSet<>(tags.entrySet());\n  }\n}\n`;
}

describe('the published flag of the manifest', () => {
  afterEach(removeTemporaryReportProjects);

  function unreadRows(published: boolean): number {
    const root = projectWithReports();
    writeFiles(root, { 'src/main/java/demo/Event.java': EVENT });
    const reports = rootReports(root);
    writeFileSync(
      path.join(reports, 'manifest.json'),
      JSON.stringify({ sourceRoots: ['src/main/java'], published }),
    );
    const found = result(UNREAD, 'demo.Event.source', 'demo/Event.java');
    writeFileSync(
      path.join(reports, 'spotbugs.sarif'),
      JSON.stringify({
        version: '2.1.0',
        runs: [{ tool: { driver: { name: 'SpotBugs' } }, results: [found] }],
      }),
    );
    const read = readingFrom(readJavaFindings)(root, {});
    return listOf(fieldOf(read, 'findings')).filter((found) => fieldOf(found, 'rule') === UNREAD)
      .length;
  }

  it('drops the fields of a published module only', () => {
    expect([unreadRows(false), unreadRows(true)]).toEqual([1, 0]);
  });
});

describe('same-named classes', () => {
  it('keeps the field of the package-private one', () => {
    const files = {
      'a/Event.java': EVENT,
      'demo/Event.java': 'class Event {\n  public String source;\n}\n',
      'Use.java': 'class Use {\n  void run() {\n    gson.toJson(new a.Event());\n  }\n}\n',
    };

    expect(remaining(files, [result(UNREAD, 'demo.Event.source')], true)).toBe(1);
  });
});

describe('names a serialiser call does not hand over', () => {
  const found = [result(UNREAD, 'demo.Event.source')];

  it.each([
    'event (1)',
    'event\n\t.name()',
    'event.name',
    `${'e'.repeat(20_000)}()`,
    `event${' '.repeat(20_000)}(1)`,
  ])('keeps the field when the argument is a call or a receiver: %#', (argument) => {
    const use = `class Use {\n  Event event;\n  void run() {\n    gson.toJson(${argument});\n  }\n}\n`;

    expect(remaining({ 'demo/Event.java': EVENT, 'Use.java': use }, found)).toBe(1);
  });
});

describe('copied entry sets of a field whose name holds a dollar sign', () => {
  it('reads the name as text, not as a pattern', () => {
    const source = entries(
      'a$b = new TreeMap<>(given);',
      'private Map<String, String> a$b',
    ).replace('(tags.entrySet())', '(a$b.entrySet())');

    expect(remaining({ 'Use.java': source }, [result(ENTRY_SETS, '', 'Use.java', 7)])).toBe(0);
  });
});

describe('copied entry sets', () => {
  const found = [result(ENTRY_SETS, '', 'Use.java', 7)];

  it('drops the copy of a map that only ever hands out distinct entries', () => {
    expect(remaining({ 'Use.java': entries('tags = new TreeMap<>(given);') }, found)).toBe(0);
  });

  it.each([
    entries('tags = given;'),
    entries('tags = new IdentityHashMap<>(given);'),
    entries('', 'Map<String, String> tags'),
    `@Data\n${entries('')}`,
    entries('').replace('copy() {', 'copy(Map<String, String> tags) {'),
    entries('').replace('(tags.entrySet())', '(other.tags.entrySet())'),
  ])('keeps it when the map may be another one', (source) => {
    expect(remaining({ 'Use.java': source }, found)).toBe(1);
  });
});

describe('CT_CONSTRUCTOR_THROW advice', () => {
  it('names a remedy for an abstract class', () => {
    expect(messages.CT_CONSTRUCTOR_THROW.fix).toBe(
      'Make the class final (records are), or validate in a static factory before a private constructor. ' +
        'Abstract class: move what throws into the subclass factory.',
    );
  });
});

describe('findings that name no source', () => {
  it('keeps an unread field of a published class it cannot find, and an entry set with no file', () => {
    const found = [
      result(UNREAD, 'demo.Gone.field'),
      { ruleId: ENTRY_SETS, message: { arguments: [] } },
    ];

    expect(remaining({ 'demo/Event.java': EVENT }, found, true)).toBe(2);
  });

  it('counts a written object held by no class', () => {
    const files = {
      'demo/Sink.java':
        'interface Sink {\n  default void a(Object value) {\n    json.toJson(value);\n' +
        '    json.toJson(this);\n    json.toJson("x");\n  }\n}\n',
      'demo/Holder.java':
        'class Holder {\n  String text = json.toJson(new Box());\n' +
        '  void b() {\n    var made = new outer.inner();\n    json.toJson(made);\n  }\n}\n',
      'demo/Box.java': 'class Box {\n  public String source;\n}\n',
    };

    expect(remaining(files, [result(UNREAD, 'Box.source'), result(UNREAD, 'Sink.source')])).toBe(1);
  });
});
