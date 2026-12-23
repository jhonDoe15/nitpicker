package p;

import jakarta.persistence.EntityManager;
import org.springframework.data.repository.Repository;
import org.springframework.jdbc.core.JdbcOperations;

class Items {
  private Repository<Object, Long> repo;
  private EntityManager em;
  private JdbcOperations jdbc;

  void saveNow(Object item) {
    repo.saveAndFlush(item);
  }

  Object saveAndFlush(Object item) {
    return repo.saveAndFlush(item);
  }

  void flushNow() {
    em.flush();
  }

  void saveThenQuery(Object item) {
    repo.saveAndFlush(item);
    em.createNativeQuery("select 1").getSingleResult();
  }

  void flushThenJdbc() {
    em.flush();
    jdbc.queryForList("select 1");
  }

  void register(Object item) {
    repo.saveAndFlush(item);
  }

  void saveNowAndMore(Object item) {
    repo.saveAndFlush(item);
    register(item);
  }

  void flushNow(Object item) {
    em.persist(item);
    em.flush();
  }

  void queryFirst() {
    em.createNativeQuery("select 1").getSingleResult();
    em.flush();
  }
}
