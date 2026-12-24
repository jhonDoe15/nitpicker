import { afterEach, describe, expect, it } from 'vitest';
import { project, removeProjects } from '../__tests__/spring-config-projects.mts';
import { withSpringTransactionFilters } from './transaction-filters.mts';
import { withoutTransactionalCallers } from './transactional-callers.mts';

const REPOSITORY = 'src/main/java/shop/JdbcPetRepository.java';
const INTERFACE = 'src/main/java/shop/PetRepository.java';
const CLIENT = 'src/main/java/shop/Clinic.java';
const RULE = 'SpringMultiWriteWithoutTransaction';

const repository = `package shop;
@Repository
public class JdbcPetRepository implements PetRepository {
  @Override
  public void delete(Pet pet) {
    visits.deleteAll(pet);
    pets.delete(pet);
  }
}
`;
const contract = 'package shop;\npublic interface PetRepository {\n  void delete(Pet pet);\n}\n';

function clinic(body: string, header = '@Service\npublic class Clinic') {
  return `package shop;\n${header} {\n  private final PetRepository repository;\n${body}\n}\n`;
}

function reported(files: Readonly<Record<string, string>>, line = 4, path = REPOSITORY): number {
  const root = project(
    { [REPOSITORY]: repository, [INTERFACE]: contract, ...files },
    { jpa: false },
  );
  return withoutTransactionalCallers([{ tool: 'pmd', rule: RULE, path, location: { line } }], {
    projectRoot: root,
    roots: ['src/main/java', 'src/main/kotlin'],
  }).length;
}

afterEach(removeProjects);

describe('multi-write findings on a method whose callers all run in a transaction', () => {
  it('drops the finding when every caller, found through the interface, is @Transactional', () => {
    expect(
      reported({
        [CLIENT]: clinic(
          '  @Transactional\n  public void deletePet(Pet pet) {\n    repository.delete(pet);\n  }',
        ),
        'src/main/java/shop/Cleanup.java': clinic(
          '  @Transactional(rollbackFor = Exception.class)\n  public void purge(Pet pet) {\n    repository.delete(pet);\n  }',
          '@Service\npublic class Cleanup',
        ),
      }),
    ).toBe(0);
  });

  it.each([
    [
      'a @Transactional class',
      '  public void deletePet(Pet pet) {\n    repository.delete(pet);\n  }',
      '@Service\n@Transactional\npublic class Clinic',
    ],
    [
      'a transaction template block',
      '  private TransactionTemplate template;\n  public void deletePet(Pet pet) {\n    template.execute(status -> {\n      repository.delete(pet);\n      return null;\n    });\n  }',
    ],
    [
      'a transaction template expression',
      '  private TransactionTemplate runner;\n  public void deletePet(Pet pet) {\n    runner.executeWithoutResult(status -> repository.delete(pet));\n  }',
    ],
  ])('drops the finding for a caller in %s', (_name: string, body: string, header?: string) => {
    expect(reported({ [CLIENT]: clinic(body, header) })).toBe(0);
  });

  it('keeps the finding when any caller is not transactional', () => {
    expect(
      reported({
        [CLIENT]: clinic(
          '  @Transactional\n  public void deletePet(Pet pet) {\n    repository.delete(pet);\n  }',
        ),
        'src/main/java/shop/PetController.java': clinic(
          '  public void remove(Pet pet) {\n    repository.delete(pet);\n  }',
          '@RestController\npublic class PetController',
        ),
      }),
    ).toBe(1);
  });

  it('keeps the finding with no caller in the project, or only callers outside main sources', () => {
    expect(reported({})).toBe(1);
    expect(
      reported({
        'src/test/java/shop/ClinicTest.java': clinic(
          '  @Transactional\n  void deletes(Pet pet) {\n    repository.delete(pet);\n  }',
          'class ClinicTest',
        ),
      }),
    ).toBe(1);
  });

  it.each([
    ['NOT_SUPPORTED', 'Propagation.NOT_SUPPORTED'],
    ['NEVER', 'Propagation.NEVER'],
    ['SUPPORTS', 'Propagation.SUPPORTS'],
  ])('keeps the finding for a caller with %s propagation', (_name, propagation) => {
    expect(
      reported({
        [CLIENT]: clinic(
          `  @Transactional(propagation = ${propagation})\n  public void deletePet(Pet pet) {\n    repository.delete(pet);\n  }`,
        ),
      }),
    ).toBe(1);
  });

  it.each([
    [
      'counts a REQUIRES_NEW caller as transactional',
      '  @Transactional(propagation = Propagation.REQUIRES_NEW)\n  public void deletePet(Pet pet) {\n    repository.delete(pet);\n  }',
      0,
    ],
    [
      'keeps the finding when a caller outside any transaction calls from a lambda or helper',
      '  public void deleteAll(List<Pet> pets) {\n    pets.forEach(pet -> repository.delete(pet));\n  }',
      1,
    ],
    [
      'keeps the finding for a call inside an execute of something that is not a transaction',
      '  public void deletePet(Pet pet) {\n    jdbc.execute(connection -> {\n      repository.delete(pet);\n      return null;\n    });\n  }',
      1,
    ],
  ])('%s', (_name, body, expected) => {
    expect(reported({ [CLIENT]: clinic(body) })).toBe(expected);
  });

  it('matches by method name on any receiver, so a same-named call elsewhere keeps the finding', () => {
    expect(
      reported({
        [CLIENT]: clinic(
          '  @Transactional\n  public void deletePet(Pet pet) {\n    repository.delete(pet);\n  }',
        ),
        'src/main/java/shop/Files.java':
          'package shop;\npublic class Files {\n  public void clean(Path path) {\n    path.delete();\n  }\n}\n',
      }),
    ).toBe(1);
  });

  function deletePet(extra = '', header?: string): string {
    return clinic(
      `${extra}  @Transactional\n  public void deletePet(Pet pet) {\n    repository.delete(pet);\n  }`,
      header,
    );
  }
  function other(body: string, header = '@Service\npublic class Other'): string {
    return clinic(body, header);
  }

  it.each([
    '    executor.submit(() -> repository.delete(pet));',
    '    executor.submit(() -> {\n      repository.delete(pet);\n    });',
    '    pets.forEach(repository::delete);',
    '    executor.execute(new Runnable() {\n      public void run() {\n        repository.delete(pet);\n      }\n    });',
  ])(
    'keeps the finding for calls in lambdas, method references and anonymous classes: %s',
    (body: string) => {
      const inTransaction = `  @Transactional\n  public void run(Pet pet) {\n${body}\n  }`;

      expect(reported({ [CLIENT]: other(inTransaction) })).toBe(1);
    },
  );

  it('identifies a transaction callback by the declared type, not by the variable name', () => {
    function callback(field: string, name: string): string {
      return other(
        `${field}  public void run(Pet pet) {\n    ${name}.execute(status -> repository.delete(pet));\n  }`,
      );
    }

    expect(
      reported({ [CLIENT]: callback('  private TransactionTemplate runner;\n', 'runner') }),
    ).toBe(0);
    expect(reported({ [CLIENT]: callback('  private Runner txRunner;\n', 'txRunner') })).toBe(1);
    expect(reported({ [CLIENT]: callback('', 'txTemplate') })).toBe(1);
  });

  it('keeps a lambda nested inside a transaction callback', () => {
    expect(
      reported({
        [CLIENT]: other(
          '  private TransactionTemplate runner;\n  public void run(Pet pet) {\n    runner.execute(status -> {\n      executor.submit(() -> repository.delete(pet));\n      return null;\n    });\n  }',
        ),
      }),
    ).toBe(1);
  });

  it('lets a method-level propagation override a transactional class', () => {
    function body(propagation: string): string {
      return `  @Transactional(propagation = Propagation.${propagation})\n  public void run(Pet pet) {\n    repository.delete(pet);\n  }`;
    }
    const header = '@Service\n@Transactional\npublic class Clinic';

    expect(reported({ [CLIENT]: clinic(body('NOT_SUPPORTED'), header) })).toBe(1);
    expect(reported({ [CLIENT]: clinic(body('NEVER'), header) })).toBe(1);
    expect(reported({ [CLIENT]: clinic(body('REQUIRED'), header) })).toBe(0);
    expect(
      reported({
        [CLIENT]: clinic(
          '  @Transactional(Transactional.TxType.REQUIRES_NEW)\n  public void run(Pet pet) {\n    repository.delete(pet);\n  }',
          '@Service\n@Transactional(propagation = Propagation.NEVER)\npublic class Clinic',
        ),
      }),
    ).toBe(0);
  });

  describe('jakarta Transactional propagation', () => {
    function jakarta(arguments_: string): string {
      return `package shop;\nimport jakarta.transaction.Transactional;\n@Service\npublic class Clinic {\n  @Transactional${arguments_}\n  public void run(Pet pet) {\n    repository.delete(pet);\n  }\n}\n`;
    }

    it.each([
      ['(Transactional.TxType.NEVER)', 1],
      ['(value = TxType.NOT_SUPPORTED)', 1],
      ['(TxType.SUPPORTS)', 1],
      ['', 0],
      ['(TxType.REQUIRES_NEW)', 0],
    ])('reads %j', (arguments_, expected) => {
      expect(reported({ [CLIENT]: jakarta(arguments_) })).toBe(expected);
    });
  });

  it('counts calls in any source, after a parenthesis and as Type::name in the declaring file', () => {
    expect(
      reported({
        [CLIENT]: deletePet(),
        'src/main/java/shop/Bulk.java': other(
          '  public void purge(Pet pet, JdbcPetRepository concrete) {\n    if (pet != null) concrete.delete(pet);\n  }',
          'public class Bulk',
        ),
      }),
    ).toBe(1);
    expect(
      reported({
        [CLIENT]: deletePet(),
        'src/main/java/shop/Generic.java': other(
          '  public <R extends Base> void purge(R repo, Pet pet) {\n    repo.delete(pet);\n  }',
          'public class Generic',
        ),
      }),
    ).toBe(1);
    expect(
      reported({
        [REPOSITORY]: repository.replace(
          '}\n}\n',
          '}\n  Consumer<Pet> bound = JdbcPetRepository::delete;\n}\n',
        ),
        [CLIENT]: deletePet(),
      }),
    ).toBe(1);
  });

  it('reads a finding on the annotation line and a call from the same class', () => {
    const own = `package shop;
@Repository
public class JdbcPetRepository implements PetRepository {
  @Override
  public void delete(Pet pet) {
    visits.deleteAll(pet);
    pets.delete(pet);
  }

  public void purge(Pet pet) {
    delete(pet);
  }
}
`;

    expect(
      reported({
        [REPOSITORY]: own,
        [CLIENT]: clinic(
          '  @Transactional\n  public void a(Pet p) {\n    repository.delete(p);\n  }',
        ),
      }),
    ).toBe(1);
  });

  it('reads Kotlin callers', () => {
    function kotlin(annotation: string): string {
      return `package shop\n@Service\nclass KotlinClinic(private val repository: PetRepository) {\n${annotation}  fun deletePet(pet: Pet) {\n    repository.delete(pet)\n  }\n}\n`;
    }

    expect(reported({ 'src/main/kotlin/shop/KotlinClinic.kt': kotlin('  @Transactional\n') })).toBe(
      0,
    );
    expect(reported({ 'src/main/kotlin/shop/KotlinClinic.kt': kotlin('') })).toBe(1);
  });

  it('runs with the other transaction filters', () => {
    const root = project(
      {
        [REPOSITORY]: repository,
        [INTERFACE]: contract,
        [CLIENT]: clinic(
          '  @Transactional\n  public void deletePet(Pet pet) {\n    repository.delete(pet);\n  }',
        ),
      },
      { jpa: false },
    );
    const findings = [
      { tool: 'pmd', rule: RULE, path: REPOSITORY, location: { line: 4 } },
      {
        tool: 'pmd',
        rule: 'SpringDataWriteWithoutTransaction',
        path: INTERFACE,
        location: { line: 3 },
      },
    ];

    expect(
      withSpringTransactionFilters(findings, {
        projectRoot: root,
        allSourceRoots: ['src/main/java'],
      }).map(({ rule }) => rule),
    ).toEqual(['SpringDataWriteWithoutTransaction']);
  });
});

describe('repository write findings whose callers all run in a transaction', () => {
  const ledgers = `package shop;
interface LedgerRepository extends JpaRepository<Ledger, Long> {
  void deleteByOwnerId(long ownerId);
}
`;
  const path = 'src/main/java/shop/LedgerRepository.java';

  function kept(service: string): number {
    const root = project(
      {
        [path]: ledgers,
        'src/main/java/shop/Cleanup.java': `package shop;\n@Service\n${service}\n`,
      },
      { jpa: false },
    );
    const finding = { tool: 'pmd', rule: 'SpringDataWriteWithoutTransaction', path };
    return withoutTransactionalCallers([{ ...finding, location: { line: 3 } }], {
      projectRoot: root,
      roots: ['src/main/java'],
    }).length;
  }
  function cleanup(methods: string, annotation = ''): string {
    return `${annotation}public class Cleanup {\n  private LedgerRepository ledgers;\n${methods}\n}`;
  }
  const removes = '{\n    ledgers.deleteByOwnerId(id);\n  }';

  it.each([
    [
      'a public @Transactional method',
      `  @Transactional\n  public void remove(long id) ${removes}`,
    ],
    [
      'a method called on itself only from a transactional one',
      `  @Transactional\n  public void all(long id) {\n    remove(id);\n  }\n  @Transactional\n  public void remove(long id) ${removes}`,
    ],
  ])('drops the finding for a call in %s', (_name, methods) => {
    expect(kept(cleanup(methods))).toBe(0);
  });

  it('reads a Kotlin caller of a repository write', () => {
    function kotlin(annotation: string): number {
      const caller = `package shop\n@Service\nclass Cleanup(private val ledgers: LedgerRepository) {\n${annotation}  fun remove(id: Long) {\n    ledgers.deleteByOwnerId(id)\n  }\n}\n`;
      const root = project(
        { [path]: ledgers, 'src/main/kotlin/shop/Cleanup.kt': caller },
        { jpa: false },
      );
      const finding = { tool: 'pmd', rule: 'SpringDataWriteWithoutTransaction', path };
      return withoutTransactionalCallers([{ ...finding, location: { line: 3 } }], {
        projectRoot: root,
        roots: ['src/main/java', 'src/main/kotlin'],
      }).length;
    }

    expect(kotlin('  @Transactional\n')).toBe(0);
    expect(kotlin('')).toBe(1);
  });

  it('drops the finding for a public method of a @Transactional class', () => {
    expect(kept(cleanup(`  public void remove(long id) ${removes}`, '@Transactional\n'))).toBe(0);
  });

  it.each([
    ['a method without a transaction', `  public void remove(long id) ${removes}`],
    [
      'a private @Transactional method',
      `  @Transactional\n  private void remove(long id) ${removes}`,
    ],
    [
      'a method its own class calls outside a transaction',
      `  public void all(long id) {\n    this.remove(id);\n  }\n  @Transactional\n  public void remove(long id) ${removes}`,
    ],
    [
      'a method reached outside a transaction through another of its own',
      `  public void start(long id) {\n    all(id);\n  }\n  @Transactional\n  public void all(long id) {\n    remove(id);\n  }\n  @Transactional\n  public void remove(long id) ${removes}`,
    ],
    [
      'a read-only transaction',
      `  @Transactional(readOnly = true)\n  public void remove(long id) ${removes}`,
    ],
    ['a final method', `  @Transactional\n  public final void remove(long id) ${removes}`],
    ['a static method', `  @Transactional\n  public static void remove(long id) ${removes}`],
    ['a start-up hook', `  @PostConstruct\n  @Transactional\n  public void remove() ${removes}`],
    [
      'an after-commit listener',
      `  @TransactionalEventListener\n  @Transactional\n  public void remove(Long id) ${removes}`,
    ],
    [
      'a method of an object built by hand',
      `  @Transactional\n  public void remove(long id) ${removes}\n  static void run() {\n    new Cleanup().remove(1);\n  }`,
    ],
  ])('keeps the finding for a call in %s', (_name, methods) => {
    expect(kept(cleanup(methods))).toBe(1);
  });

  it('keeps the finding when a subclass calls the method on itself', () => {
    const remove = `  @Transactional\n  public void remove(long id) ${removes}`;
    const nightly = 'class Nightly extends Cleanup {\n  void run() {\n    remove(1);\n  }\n}';
    expect(kept(`${cleanup(remove)}\n${nightly}`)).toBe(1);
  });

  it('settles methods that call one another without retrying every order', () => {
    const names = Array.from({ length: 30 }, (_, index) => `step${String(index)}`);
    const calls = names.map((name) => `    ${name}(id);`).join('\n');
    const methods = names.map((name) => `  public void ${name}(long id) {\n${calls}\n  }`);
    const all = `  public void remove(long id) ${removes}\n${methods.join('\n')}`;
    const mutual = all.replace(
      'ledgers.deleteByOwnerId(id);',
      `ledgers.deleteByOwnerId(id);\n${calls}`,
    );
    expect(kept(cleanup(mutual, '@Transactional\n'))).toBe(0);
  });
});
