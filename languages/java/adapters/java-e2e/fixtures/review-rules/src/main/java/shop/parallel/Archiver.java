package shop.parallel;

import jakarta.persistence.EntityManager;
import java.util.List;
import org.springframework.transaction.annotation.Transactional;

public class Archiver {
  private final EntityManager entityManager;

  public Archiver(EntityManager entityManager) {
    this.entityManager = entityManager;
  }

  @Transactional
  public void touchAll(List<Long> ids) {
    ids.parallelStream().forEach(id -> entityManager.find(Object.class, id)); // violation: IoCallInLoop, ParallelStreamInTransaction
  }

  @Transactional
  public List<String> labels(List<Long> ids) {
    return ids.parallelStream().map(id -> "entry-" + id).toList();
  }
}
