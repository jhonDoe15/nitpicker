import { describe, expect, it } from 'vitest';
import { logsInput, sourceFacts, sourceMethodName } from './input-evidence.mts';

const SHAPES = `package lab;

import jakarta.servlet.http.HttpServletRequest;
import org.apache.kafka.clients.consumer.ConsumerRecord;
import org.springframework.messaging.Message;

public class Shapes {
    private final String stageLabel = System.getenv("STAGE");

    public void internalIds(Parcel p, String template) {
        log.info("processing tenant {} rule {}", p.tenantId(), stageLabel);
        log.debug("running: " + template);
    }
    public void jakartaHeader(HttpServletRequest request) {
        log.info("got header {}", request.getHeader("X-Name"));
        String agent = request.getHeader("User-Agent");
        String trimmed = agent.trim();
        log.info("agent " + trimmed);
    }
    public void param(@RequestParam("name") final String name, String other, @RequestParam int page) {
        log.info("param " + other);
        log.info("param "
            + name);
        log.info("page {}", page);
        log.info("loaded {}", config.name);
    }
    public void body(@Valid @RequestBody Parcel parcel) throws IOException {
        log.info("body " + parcel.name());
        audit(parcel.name(), "fixed");
    }
    private void audit(String value, String kind) {
        log.info("audit " + value);
        log.info("kind " + kind);
    }
    @KafkaListener(topics = "t", groupId = "g")
    public void listen(String payload, Acknowledgment ack, @Header(KafkaHeaders.RECEIVED_TOPIC) String topic) {
        repository.findAll().forEach(row -> log.info("payload " + payload));
        log.info("count {}", repository.count());
        log.info("ack {} topic {}", ack, topic);
    }
    @GetMapping("/find")
    public List<Item> find(String query, Model model) {
        log.info("query " + query);
        log.info("model " + model);
        return List.of();
    }
    public void record(ConsumerRecord<String, String> record) {
        log.info("value " + record.value());
    }
    public void message(Message<String> message) {
        log.info("message " + message.getPayload());
    }
    public void comment(@RequestParam String name) {
        log.info("name is fixed " + /* name */ "x" + "name");
    }
    public void inline(@RequestParam String q) { log.info("inline " + q); }
    @Bean
    public Consumer<String> sink() {
        return incoming -> log.info("got " + incoming);
    }
    public Shapes(@Value("\${app.label}") String label) {
        log.info("label " + label);
    }
}
`;

function lineOf(text: string, needle: string): number {
  return text.split('\n').findIndex((line) => line.includes(needle)) + 1;
}

describe('logsInput', () => {
  const view = sourceFacts(SHAPES);

  it.each([
    ['internalIds', 'processing tenant', false],
    ['internalIds', 'running: ', false],
    ['jakartaHeader', 'got header', true],
    ['jakartaHeader', 'agent " + trimmed', true],
    ['param', '"param " + other', false],
    ['param', '+ name);', true],
    ['param', 'page {}', false],
    ['param', 'loaded {}', false],
    ['body', 'body ', true],
    ['audit', 'audit ', true],
    ['audit', 'kind ', false],
    ['listen', 'payload ', true],
    ['listen', 'count {}', false],
    ['listen', 'ack {} topic', false],
    ['find', 'query ', true],
    ['find', 'model ', false],
    ['record', 'value ', true],
    ['message', 'message ', true],
    ['comment', 'name is fixed', false],
    ['inline', 'inline ', true],
    ['sink', 'got " + incoming', true],
    ['Shapes', 'label ', false],
  ])('%s at "%s" is %s', (method, needle, expected) => {
    expect(logsInput(view, method, lineOf(SHAPES, needle))).toBe(expected);
  });

  it('does not count a domain class named Message without a messaging import', () => {
    const source = SHAPES.replace('import org.springframework.messaging.Message;\n', '');

    expect(logsInput(sourceFacts(source), 'message', lineOf(source, 'message '))).toBe(false);
  });

  it('counts a fully qualified JMS message', () => {
    const source = [
      'class Listener {',
      '    public void onMessage(javax.jms.Message message) {',
      '        log.info("got " + message.getBody(String.class));',
      '    }',
      '}',
    ].join('\n');

    expect(logsInput(sourceFacts(source), 'onMessage', 3)).toBe(true);
  });

  it('reads Kotlin parameters, name before type, and function types', () => {
    const source = [
      'class Api {',
      '    fun find(cb: (String) -> Unit, @RequestParam("q") query: String, limit: Int): List<Item> {',
      '        log.info("query $query")',
      '        log.info("limit $limit")',
      '        return emptyList()',
      '    }',
      '    fun one(@RequestParam q: String) = log.info("q $q")',
      '}',
    ].join('\n');

    const kotlin = sourceFacts(source);

    expect(logsInput(kotlin, 'find', 3)).toBe(true);
    expect(logsInput(kotlin, 'find', 4)).toBe(false);
    expect(logsInput(kotlin, 'one', 7)).toBe(true);
  });

  it('finds no evidence for a line outside the file', () => {
    expect(logsInput(view, 'body', 500)).toBe(false);
  });
});

describe('sourceMethodName', () => {
  it('names the method that holds a lambda, and the class for a constructor', () => {
    expect(sourceMethodName('lambda$listen$0', 'Shapes')).toBe('listen');
    expect(sourceMethodName('listen', 'Shapes')).toBe('listen');
    expect(sourceMethodName('<init>', 'Shapes')).toBe('Shapes');
    expect(sourceMethodName('lambda$new$2', 'Shapes')).toBe('Shapes');
  });
});

const LONG_CHAIN = [
  'class Chain {',
  '    public void run(@RequestParam String q) {',
  '        String text = ""',
  ...Array.from({ length: 14 }, () => '            + "a"'),
  '            + q;',
  '        log.info("t " + text);',
  '    }',
  '}',
];

const OPEN_CALL = [
  'class Open {',
  '    public void run(@RequestParam String q) {',
  '        log.info(',
  ...Array.from({ length: 14 }, () => '            "a",'),
  '            q);',
  '    }',
  '}',
];

const EDGES: [string, string[], string, number, boolean][] = [
  ['a call that continues beyond the statement window', LONG_CHAIN, 'run', 19, false],
  ['a call that stays open beyond the statement window', OPEN_CALL, 'run', 3, false],
  [
    'a for loop without a variable and a parameter without a type',
    [
      'class A {',
      ' void f(q) {',
      ' for (: q) { log.info(q); }',
      ' if (q != null) { log.info(q); }',
      ' }',
      '}',
    ],
    'f',
    4,
    false,
  ],
  [
    'a call that passes more values than the method takes',
    [
      'class A {',
      ' void f(@RequestParam String q) { g(q, q); }',
      ' void g(String a) { log.info(a); }',
      '}',
    ],
    'g',
    3,
    true,
  ],
  [
    'an unterminated statement at the end of the file',
    ['class A { void f(@RequestParam String q) {', ' log.info(q)'],
    'f',
    2,
    true,
  ],
  [
    'a statement of an unknown method',
    ['class A {', ' void f(@RequestParam String q) { log.info(q); }', '}'],
    'g',
    2,
    false,
  ],
  [
    'a call whose parentheses never close',
    ['class A {', ' void f(@RequestParam String q {', ' log.info(q);'],
    'f',
    3,
    false,
  ],
  [
    'a declaration without a body',
    ['class A {', ' Foo foo(a);', ' void f(@RequestParam String q) { log.info(q); }', '}'],
    'f',
    3,
    true,
  ],
  [
    'a Kotlin expression body at the end of the file',
    ['fun f(@RequestParam q: String) = log.info(q)'],
    'f',
    1,
    true,
  ],
  [
    'a Kotlin parameter without a name',
    ['fun f(: String, @RequestParam q: String) {', ' log.info(q)', '}'],
    'f',
    2,
    true,
  ],
  [
    'a Java parameter without a name',
    ['class A {', ' void f(@Foo, @RequestParam String q) {', ' log.info(q);', ' }', '}'],
    'f',
    3,
    true,
  ],
  [
    'a generic parameter and a lambda argument',
    [
      'class A {',
      ' void f(Map<String, List<String>> m, @RequestParam String q) {',
      ' m.forEach((k, v) -> log.info(q, k->v));',
      ' }',
      '}',
    ],
    'f',
    3,
    true,
  ],
];

describe('logsInput on odd sources', () => {
  it.each(EDGES)('reads %s', (_name, lines, method, line, expected) => {
    expect(logsInput(sourceFacts(lines.join('\n')), method, line)).toBe(expected);
  });
});
