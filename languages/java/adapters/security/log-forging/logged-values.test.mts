import { describe, expect, it } from 'vitest';
import { sourceView } from './evidence/method-headers.mts';
import { loggedValues } from './logged-values.mts';

const SOURCE = `package lab;
class Items {
  private final Long owner = 1L;
  private String label;

  void get(Long id, UUID key, String name, State state, ResponseEntity<String> response, Object body) {
    log.info("item {} of {} in {}", id, this.owner, State.ACTIVE);
    log.warn("upstream {}", response.getStatusCode());
    log.info("key " + key.toString() + " at " + Instant.now());
    log.info("state {} {}", state.name(), body.hashCode());
    log.info("name {}", name);
    log.info("label {}", label);
    log.info("mixed {} {}", id, name);
    log.info("unknown {}", response.getBody());
    log.info("chain {}", id.describe());
  }

  void shadowed(List<String> rows) {
    rows.forEach(owner -> log.info("row {}", owner));
    String id = rows.get(0);
    log.info("row {}", id);
  }

  void tricky(boolean flag, Object o) {
    log.info("ternary {}", flag ? label : rows.size());
    log.info("inherited {}", userInput);
    log.info("nested {}", code);
    for (Long value : ids) {}
    log.info("shadow {}", value);
    if (o instanceof String total && !total.isEmpty()) {
      log.info("pattern {}", total);
    }
    String array[] = names();
    log.info("array {}", array);
  }

  void other(Long userInput, Long total, Long array) {}

  private String value;

  static class Dto {
    Long code;
  }

  void status(ResponseEntity<String> response) {
    log.info("status {} {}", HttpStatus.OK, response.getStatusCode().value());
  }

  void read(String payload) {
    try {
      store.save(payload);
    } catch (StoreException e) {
      log.warn("cannot store: {}", e.getMessage());
      log.warn("cannot store {}", 7, e);
    }
    try {
      mapper.readValue(payload, Row.class);
    } catch (JsonProcessingException e) {
      log.warn("cannot read: {}", e.getMessage());
    }
    try {
      Integer.parseInt(payload);
    } catch (Exception e) {
      log.warn("cannot read: {}", e.getMessage());
    }
    try {
      Integer.parseInt(payload);
      entry.save();
    } catch (Exception e) {
      log.warn("cannot read: {}", e.getMessage());
    }
    try {
      new URL(payload);
    } catch (IOException e) {
      log.warn("cannot read: {}", e.getMessage());
    } finally {
      retry(1);
    }
  }
}
`;
const view = sourceView(SOURCE);
const isEnum = (name: string): boolean => name === 'State';

function linesOf(needle: string): number[] {
  return SOURCE.split('\n').flatMap((line, index) => (line.includes(needle) ? [index + 1] : []));
}

function valuesAt(needle: string): string[] {
  return linesOf(needle).map((line) => loggedValues({ view, isEnum }, line));
}

describe('loggedValues', () => {
  it.each(['item {} of', 'upstream {}', '"key "', 'state {} {}'])(
    'reads only values that cannot hold a line break in %s',
    (needle) => {
      expect(valuesAt(needle)).toEqual(['safe']);
    },
  );

  it('reads status codes as numbers', () => {
    expect(valuesAt('status {}')).toEqual(['safe']);
  });

  it.each(['ternary {}', 'inherited {}', 'nested {}', 'shadow {}', 'pattern {}', 'array {}'])(
    'does not take the type of another declaration for %s',
    (needle) => {
      expect(valuesAt(needle)).toEqual(['unknown']);
    },
  );

  it.each(['name {}', 'label {}', 'mixed {}', 'unknown {}', 'chain {}', 'row {}'])(
    'keeps text of unknown content in %s',
    (needle) => {
      expect(valuesAt(needle).every((value) => value === 'unknown')).toBe(true);
    },
  );

  it('tells a message of an exception apart from one that echoes its input', () => {
    expect(valuesAt('cannot store')).toEqual(['messages', 'messages']);
    expect(valuesAt('cannot read')).toEqual(['unknown', 'unknown', 'unknown', 'unknown']);
  });

  it('answers unknown for a line without one log call', () => {
    expect(valuesAt('class Items')).toEqual(['unknown']);
    expect(loggedValues({ view, isEnum }, 900)).toBe('unknown');
  });
});
