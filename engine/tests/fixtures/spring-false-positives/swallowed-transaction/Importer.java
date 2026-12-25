package shop;

import com.fasterxml.jackson.databind.ObjectMapper;
import java.io.IOException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.function.Supplier;
import jakarta.persistence.EntityManager;
import jakarta.persistence.NoResultException;
import jakarta.persistence.TypedQuery;
import org.slf4j.Logger;
import org.springframework.transaction.TransactionStatus;
import org.springframework.transaction.annotation.Transactional;
import org.springframework.transaction.interceptor.TransactionAspectSupport;

@Transactional
class Importer {
  private final ItemService items;
  private final ObjectMapper mapper;
  private final EntityManager entityManager;
  private final Logger log;
  private Supplier<String> supplier;

  public void parsesJson(String text) {
    try {
      mapper.readTree(text);
      Integer.parseInt(text);
      log.debug("parsed {}", text);
    } catch (Exception e) {
      clear();
    }
  }

  public void deletesAFile(String name) {
    try {
      Files.deleteIfExists(Path.of(name));
    } catch (Exception e) {
      clear();
    }
  }

  public void rollsBackByHand() {
    try {
      items.save();
    } catch (RuntimeException e) {
      TransactionAspectSupport.currentTransactionStatus().setRollbackOnly();
    }
  }

  public void rollsBackTheStatusItWasGiven(TransactionStatus status) {
    try {
      items.save();
    } catch (RuntimeException e) {
      log.warn("rolled back", e);
      status.setRollbackOnly();
    }
  }

  public void rethrowsThroughAHelper() {
    try {
      items.save();
    } catch (RuntimeException e) {
      fail(e);
    }
    try {
      items.save();
    } catch (RuntimeException e) {
      this.fail(e);
    }
  }

  public Object findsNothing(String id) {
    try {
      TypedQuery<Object> query = entityManager.createQuery("select i from Item i where i.id = :id", Object.class);
      return query.setParameter("id", id).getSingleResult();
    } catch (NoResultException e) {
      return null;
    }
  }

  public Object findsNothingInOneChain(String id) {
    try {
      return entityManager.createQuery("select 1", Object.class).setParameter("id", id).getSingleResult();
    } catch (NoResultException e) {
      return null;
    }
  }

  public void saves() {
    try {
      items.save();
    } catch (RuntimeException e) { // reported: a bean call
      clear();
    }
  }

  public void savesWhatItParsed(String text) {
    try {
      items.save(mapper.readTree(text));
    } catch (Exception e) { // reported: a bean call around a parse
      clear();
    }
  }

  public void callsItself() {
    try {
      clear();
    } catch (RuntimeException e) { // reported: an own method may call anything
      clear();
    }
  }

  public void runsAFunction() {
    try {
      supplier.get();
    } catch (RuntimeException e) { // reported: a function may call anything
      clear();
    }
  }

  public void passesAReference(java.util.List<String> names) {
    try {
      names.forEach(items::remove);
    } catch (RuntimeException e) { // reported: a method reference
      clear();
    }
  }

  public void passesALambda(String name) {
    try {
      Files.walk(Path.of(name)).forEach(path -> items.save());
    } catch (IOException | RuntimeException e) { // reported: a lambda
      clear();
    }
  }

  public void buildsAProjectObject() {
    try {
      new Job(items);
    } catch (RuntimeException e) { // reported: a project constructor
      clear();
    }
  }

  public void flushes() {
    try {
      entityManager.flush();
    } catch (RuntimeException e) { // reported: a write
      clear();
    }
  }

  public Object asksAServiceForOne() {
    try {
      return items.one();
    } catch (NoResultException e) { // reported: the exception can leave a transactional bean
      return null;
    }
  }

  public void rollsBackOnlySometimes(boolean broken) {
    try {
      items.save();
    } catch (RuntimeException e) { // reported: one path goes on
      if (broken) {
        TransactionAspectSupport.currentTransactionStatus().setRollbackOnly();
      }
    }
  }

  public void callsAHelperThatMayReturn(boolean broken) {
    try {
      items.save();
    } catch (RuntimeException e) { // reported: the helper may return
      failIf(broken, e);
    }
  }

  public void callsAHelperOfAnotherBean() {
    try {
      items.save();
    } catch (RuntimeException e) { // reported: the helper is not in sight
      items.fail(e);
    }
  }

  public void leavesBeforeRollingBack(boolean known, TransactionStatus status) {
    try {
      items.save();
    } catch (RuntimeException e) { // reported: returns before it marks
      if (known) {
        return;
      }
      status.setRollbackOnly();
    }
    try {
      items.save();
    } catch (RuntimeException e) { // reported: returns before the helper
      if (known) {
        return;
      }
      fail(e);
    }
  }

  public void skipsTheHelper(java.util.List<String> names) {
    for (String name : names) {
      try {
        items.remove(name);
      } catch (RuntimeException e) { // reported: continues before the helper
        if (name.isEmpty()) {
          continue;
        }
        fail(e);
      }
    }
  }

  public void dropsTheRethrow() {
    try {
      items.save();
    } catch (RuntimeException e) { // reported: the finally drops what the helper throws
      fail(e);
    } finally {
      return;
    }
  }

  public void marksSomethingElse(Order order) {
    try {
      items.save();
    } catch (RuntimeException e) { // reported: not a transaction
      order.setRollbackOnly();
    }
  }

  public void closesAResource(UnitOfWork work, String text) {
    try (work) {
      mapper.readTree(text);
    } catch (Exception e) { // reported: close of a project type
      clear();
    }
    try (UnitOfWork copy = work) {
      mapper.readTree(text);
    } catch (Exception e) { // reported: close of a project variable
      clear();
    }
  }

  public void iteratesAProjectType(UnitOfWork rows) {
    try {
      for (String row : rows) {
        mapper.readTree(row);
      }
    } catch (Exception e) { // reported: a project iterator
      clear();
    }
  }

  public void closesAReader(Path path) {
    try (var reader = Files.newBufferedReader(path)) {
      mapper.readTree(reader);
    } catch (Exception e) {
      clear();
    }
  }

  private void clear() {}

  private void fail(RuntimeException cause) {
    log.error("failed", cause);
    throw new IllegalStateException(cause);
  }

  private void failIf(boolean broken, RuntimeException cause) {
    if (!broken) {
      return;
    }
    throw cause;
  }
}
