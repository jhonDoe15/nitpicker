import { describe, expect, it } from 'vitest';
import { QUERY_TEXT_RULE } from '../../../catalog/rules/review-rule-names.mts';
import { sourceRunners } from '../test-support/source-runners.mts';

const { java, kotlin } = sourceRunners({
  rule: QUERY_TEXT_RULE,
  pick: (data) => data['name'],
  java: {
    file: 'Mapper.java',
    wrap: (body) => `class Mapper {\n  String build(String group) {\n${body}\n  }\n}\n`,
  },
  kotlin: {
    file: 'Mapper.kt',
    wrap: (body) => `class Mapper {\n  fun build(group: String): String {\n${body}\n  }\n}\n`,
  },
});

describe('MalformedQueryText in Java', () => {
  it('reports an operator with no operand, as in the config mapper fix', () => {
    expect(
      java(
        'String where = " WHERE 1=1";\nif (group != null) {\nwhere += ' +
          '" AND group_id LIKE ";\nparams.add(group);\n}\nreturn where;',
      ),
    ).toEqual(['operand']);
    expect(java('return jdbc.query("SELECT * FROM t WHERE a = ", mapper);')).toEqual(['operand']);
  });

  it('reports an insert with fewer values than columns', () => {
    expect(
      java(
        'return "INSERT INTO lock_table (a, b, c, d, created, ' +
          'modified, status) "\n + "values (?, ?, ?, ?, SYSDATETIME(), ' +
          'SYSDATETIME())";',
      ),
    ).toEqual(['count']);
  });

  it('reports parts that run two words together', () => {
    expect(java('return "SELECT * FROM t" + "WHERE a = ?";')).toEqual(['joined']);
    expect(java('String s = "if x then" + "redis.call(\'get\', k) end";\nreturn s;')).toEqual([
      'joined',
    ]);
  });

  it('allows complete text, builders and appended fragments that continue', () => {
    expect(
      java(
        'String where = "";\nwhere += " AND group_id LIKE ?";\nparams.add(group);\nreturn where;',
      ),
    ).toEqual([]);
    expect(
      java('String where = "";\nwhere += " AND group_id LIKE ";\nwhere += "?";\nreturn where;'),
    ).toEqual([]);
    expect(java('return "SELECT * FROM t WHERE a = " + group;')).toEqual([]);
    expect(java('return "SELECT * FROM t " + "WHERE a = ?";')).toEqual([]);
    expect(java('return "SELECT * FROM t" + " WHERE a = ?";')).toEqual([]);
    expect(java('return "INSERT INTO t (a, b) VALUES (?, now())";')).toEqual([]);
    expect(java('sb.append(" AND a = ").append(value);\nreturn sb.toString();')).toEqual([]);
    expect(java('String label = "Select a value =";\nlog(label);\nreturn label;')).toEqual([]);
    expect(java('String name = "user_" + "name";\nreturn name;')).toEqual([]);
  });

  it('reads an escaped line break or tab at the join as a separator', () => {
    expect(
      java(
        'return "SELECT o.id, COUNT(*) AS lines\\n" +\n"FROM orders o \\n" +\n' +
          '"JOIN order_line l ON l.order_id = o.id\\n" +\n"GROUP BY o.id";',
      ),
    ).toEqual([]);
    expect(java('return "SELECT * FROM t\\t" + "WHERE a = ?";')).toEqual([]);
    expect(java('return "SELECT * FROM t\\r\\n" + "where a = ?";')).toEqual([]);
    expect(java('return """\n  SELECT * FROM t\n  """ + "WHERE a = ?";')).toEqual([]);
    expect(java('return "SELECT o.id" + "FROM orders o";')).toEqual(['joined']);
    expect(java('return """\n  SELECT * FROM t\\\n""" + "WHERE a = ?";')).toEqual(['joined']);
    expect(java('return "SELECT * FROM t\\u0020" + "WHERE a = ?";')).toEqual([]);
    expect(java('return "SELECT * FROM t\\040" + "WHERE a = ?";')).toEqual([]);
  });
});

describe('MalformedQueryText in Kotlin', () => {
  it('reports the same slips', () => {
    expect(kotlin('return jdbc.query("SELECT * FROM t WHERE a = ", mapper)')).toEqual(['operand']);
    expect(kotlin('return "SELECT * FROM t" + "WHERE a = ?"')).toEqual(['joined']);
    expect(kotlin('return "SELECT * FROM t WHERE a = $group"')).toEqual([]);
    expect(kotlin('return "SELECT * FROM \\$table" + "WHERE a = ?"')).toEqual(['joined']);
    expect(kotlin('return "SELECT * FROM t\\n" + "WHERE a = ?"')).toEqual([]);
    expect(kotlin('return "SELECT * FROM t\\u0020" + "WHERE a = ?"')).toEqual([]);
    expect(kotlin('return """\n  SELECT * FROM t\n  """ + "WHERE a = ?"')).toEqual([]);
    expect(kotlin('return """SELECT * FROM t""" + "WHERE a = ?"')).toEqual(['joined']);
  });
});

describe('MalformedQueryText in Kotlin assignments', () => {
  it('reads an assigned fragment as complete when the next line leaves it unused', () => {
    expect(kotlin('val where = " AND group_id LIKE "\nparams.add(group)\nreturn where')).toEqual([
      'operand',
    ]);
    expect(kotlin('var where = " WHERE a = "\nwhere += "?"\nreturn where')).toEqual([]);
  });
});
