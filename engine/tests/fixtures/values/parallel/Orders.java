package values.parallel;

import jakarta.persistence.EntityManager;
import java.util.List;
import org.springframework.data.repository.Repository;
import org.springframework.jdbc.core.JdbcOperations;
import org.springframework.transaction.annotation.Transactional;

public class Orders {
  private final Repository<String, Long> repository;
  private final EntityManager entityManager;
  private final JdbcOperations jdbc;

  public Orders(Repository<String, Long> repository, EntityManager entityManager, JdbcOperations jdbc) {
    this.repository = repository;
    this.entityManager = entityManager;
    this.jdbc = jdbc;
  }

  @Transactional
  public void saveAll(List<String> names) {
    names.parallelStream().forEach(n -> repository.count()); // violation: ParallelStreamInTransaction
  }

  @Transactional
  public void flushAll(List<String> names) {
    names.stream().parallel().map(String::trim).forEach(n -> entityManager.find(String.class, n)); // violation: ParallelStreamInTransaction
  }

  @Transactional
  public int countAll(List<String> names) {
    return names.parallelStream().mapToInt(n -> jdbc.queryForObject("select 1", Integer.class)).sum(); // violation: ParallelStreamInTransaction
  }

  @Transactional
  public void sequentialSave(List<String> names) {
    names.stream().forEach(n -> repository.count());
  }

  @Transactional
  public void sequentialAfterParallel(List<String> names) {
    names.parallelStream().sequential().forEach(n -> repository.count());
  }

  @Transactional
  public List<Integer> onlyComputes(List<String> names) {
    return names.parallelStream().map(String::length).toList();
  }

  @Transactional
  public void afterCollect(List<String> names) {
    names.parallelStream().map(String::trim).toList().forEach(n -> repository.count());
  }

  public void notTransactional(List<String> names) {
    names.parallelStream().forEach(n -> repository.count()); // violation: ParallelStreamBlockingIo
  }
}

@Transactional
class Archive {
  private final Repository<String, Long> repository;

  Archive(Repository<String, Long> repository) {
    this.repository = repository;
  }

  void deleteAll(List<String> names) {
    names.parallelStream().forEach(n -> repository.count()); // violation: ParallelStreamInTransaction
  }
}
