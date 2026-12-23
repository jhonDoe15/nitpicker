import { afterEach, describe, expect, it } from 'vitest';
import { project, removeProjects } from '../../spring/__tests__/spring-config-projects.mts';
import { withoutBackReferences } from './back-references.mts';

const ROOT = 'src/main/java/shop';
const RULE_FILE = `${ROOT}/Rule.java`;
const rule = `package shop;
@Entity
public class Rule {
  @ManyToOne
  @JoinColumn(name = "owner_id")
  private Owner owner;
}
`;
const owner = `package shop;
@Entity
public class Owner {
  @OneToMany(mappedBy = "owner")
  private List<Rule> rules;
}
`;

function repository(methods: string, supertypes = 'JpaRepository<Rule, Long>'): string {
  return `package shop;\npublic interface Rules extends ${supertypes} {\n${methods}\n}\n`;
}

function kept(files: Readonly<Record<string, string>>): number {
  const root = project(
    { [RULE_FILE]: rule, [`${ROOT}/Owner.java`]: owner, ...files },
    { jpa: false },
  );
  const finding = { tool: 'pmd', rule: 'JpaLazyFetching', path: RULE_FILE, location: { line: 4 } };
  return withoutBackReferences([finding], { projectRoot: root, sourceRoots: ['src/main/java'] })
    .length;
}

function service(body: string): Record<string, string> {
  return { [`${ROOT}/Service.java`]: `package shop;\nclass Service {\n${body}\n}\n` };
}

afterEach(removeProjects);

describe('lazy fetching findings on a back-reference', () => {
  it.each([
    ['no query at all', {}],
    [
      'derived finders on the reference',
      {
        [`${ROOT}/Rules.java`]: repository(
          '  List<Rule> findByOwnerAndName(Owner owner, String name);\n' +
            '  List<Rule> findByOwnerId(long id);\n  long countByName(String name);',
        ),
      },
    ],
    [
      'a query bound on the reference',
      {
        [`${ROOT}/Rules.java`]: repository(
          '  @Query("select r from Rule r where r.owner = :owner and r.name = :name")\n' +
            '  List<Rule> named(Owner owner, String name);',
        ),
      },
    ],
    [
      'lookups by id',
      service('  Object one(EntityManager em) { return em.find(Rule.class, 1L); }'),
    ],
  ])('drops the finding with %s', (_name, files) => {
    expect(kept(files)).toBe(0);
  });

  it.each([
    ['a derived finder on another column', repository('  List<Rule> findByName(String name);')],
    [
      'a finder that reads either column',
      repository('  List<Rule> findByOwnerOrName(Owner o, String n);'),
    ],
    ['a finder over many references', repository('  List<Rule> findByOwnerIdIn(List<Long> ids);')],
    ['a finder over many ids', repository('  List<Rule> findByIdIn(List<Long> ids);')],
    [
      'a query over many references',
      repository(
        '  @Query("select r from Rule r where r.owner in :all")\n  List<Rule> f(List<Owner> all);',
      ),
    ],
    ['a method without a readable query', repository('  List<Rule> everything();')],
    ['an unfiltered query', repository('  @Query("select r from Rule r")\n  List<Rule> all();')],
    [
      'a query held in a constant',
      repository('  String ALL = "from Rule r";\n  @Query(ALL)\n  List<Rule> all();'),
    ],
    ['specifications', repository('', 'JpaRepository<Rule, Long>, JpaSpecificationExecutor<Rule>')],
    ['a custom fragment', repository('', 'JpaRepository<Rule, Long>, RulesCustom')],
  ])('keeps the finding with %s', (_name, text) => {
    expect(kept({ [`${ROOT}/Rules.java`]: text })).toBe(1);
  });

  it.each([
    ['a findAll call', '  Object all(Rules rules) { return rules.findAll(); }'],
    ['a findAll reference', '  Supplier<Object> all(Rules rules) { return rules::findAll; }'],
    ['a findAll through an accessor', '  Object all(Holder h) { return h.rules().findAll(); }'],
    ['a repository held by type argument', '  JpaRepository<shop.Rule, Long> repo;'],
  ])('keeps the finding with %s', (_name, body) => {
    const holder = 'package shop;\ninterface Holder {\n  Rules rules();\n}\n';
    const files = { [`${ROOT}/Rules.java`]: repository(''), [`${ROOT}/Holder.java`]: holder };
    expect(kept({ ...files, ...service(body) })).toBe(1);
  });

  it.each([
    ['a criteria root', '  void all(CriteriaQuery<?> query) { query.from(Rule.class); }'],
    ['an unfiltered entity manager query', '  String all = "select r from Rule r";'],
    [
      'a join onto the entity',
      '  String all = "select o from Other o join Rule r on r.id = o.rule";',
    ],
    [
      'a native query on its table',
      '  Object all(EntityManager em) { return em.createNativeQuery("select * from rule"); }',
    ],
    [
      'query text built at run time',
      '  String all(String type) { return "select r from " + type; }',
    ],
  ])('keeps the finding with %s', (_name, body) => {
    expect(kept(service(body))).toBe(1);
  });

  it('keeps a reference when a getter maps another relation or the entity is renamed', () => {
    const audit =
      'package shop;\n@Entity\nclass Audit {\n  @ManyToOne\n  public Rule getRule() { return null; }\n}\n';
    expect(kept({ [`${ROOT}/Audit.java`]: audit })).toBe(1);
    expect(kept({ [RULE_FILE]: rule.replace('@Entity', '@Entity(name = "Ru")') })).toBe(1);
  });

  it('keeps a reference with no inverse collection, or with another way to the entity', () => {
    expect(
      kept({ [`${ROOT}/Owner.java`]: 'package shop;\n@Entity\npublic class Owner {}\n' }),
    ).toBe(1);
    const audit =
      'package shop;\n@Entity\npublic class Audit {\n  @ManyToOne\n  private Rule rule;\n}\n';
    expect(kept({ [`${ROOT}/Audit.java`]: audit })).toBe(1);
  });
});
