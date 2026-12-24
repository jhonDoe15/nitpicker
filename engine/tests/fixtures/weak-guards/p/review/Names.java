package p.review;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertNotNull;
import static org.junit.jupiter.api.Assertions.assertNull;

import java.util.List;
import java.util.Map;

class Names {
  interface Repo {
    Object findByNameAndAddress(String name);
    Object findByIdAndDeletedFalse(int id);
    Object getNameAndSettings();
    Object findByNameAndUpdatedAt(String name);
    Object nextOffsets();
    Object startOffset();
    Object openOrders();
    Object updateTime();
    Object request();
    Object postCount();
    Object connectTimeout();
    Object exchangeRate();
    Object pullRequest();
    Object leaseTime();
    Object loadUserByUsername(String name);
    Object fetchById(int id);
  }

  interface Source {
    Object next();
    Object nextInt();
    Object readLine();
    Object start();
    Object open();
    Object update();
    Object borrow();
    Object obtain();
    Object lease();
    Object pull();
    Object exchange();
    Object post(String url);
    Object replace(String key);
    Object enqueue(String key);
    Object persist(String key);
    Object connect();
    Object getNextId();
    Object tryPoll();
    Object doPoll();
    Object findAndModify(String key);
    Object findOneAndReplace(String key);
    Object pollFirst();
    Object createOrder();
    Object getAndIncrement();
  }

  void aCompoundOfNounsIsARead(Repo repo) {
    assertNotNull(repo.findByNameAndAddress("a"));
    assertEquals("x", repo.findByNameAndAddress("a"));
    assertNotNull(repo.findByIdAndDeletedFalse(1));
    assertEquals("x", repo.findByIdAndDeletedFalse(1));
    assertNotNull(repo.getNameAndSettings());
    assertEquals("x", repo.getNameAndSettings());
    assertNotNull(repo.findByNameAndUpdatedAt("a"));
    assertEquals("x", repo.findByNameAndUpdatedAt("a"));
  }

  void aNounThatStartsLikeAVerbIsARead(Repo repo) {
    assertNotNull(repo.nextOffsets());
    assertEquals("x", repo.nextOffsets());
    assertNotNull(repo.startOffset());
    assertEquals("x", repo.startOffset());
    assertNotNull(repo.openOrders());
    assertEquals("x", repo.openOrders());
    assertNotNull(repo.updateTime());
    assertEquals("x", repo.updateTime());
    assertNotNull(repo.request());
    assertEquals("x", repo.request());
    assertNotNull(repo.postCount());
    assertEquals("x", repo.postCount());
    assertNotNull(repo.connectTimeout());
    assertEquals("x", repo.connectTimeout());
    assertNotNull(repo.exchangeRate());
    assertEquals("x", repo.exchangeRate());
    assertNotNull(repo.pullRequest());
    assertEquals("x", repo.pullRequest());
    assertNotNull(repo.leaseTime());
    assertEquals("x", repo.leaseTime());
  }

  void aLookupByLoadOrFetchIsARead(Repo repo) {
    assertNotNull(repo.loadUserByUsername("a"));
    assertEquals("x", repo.loadUserByUsername("a"));
    assertNotNull(repo.fetchById(7));
    assertEquals("x", repo.fetchById(7));
  }

  void aVerbGivesAnotherValue(Source source) {
    assertNotNull(source.next()); // weak
    assertEquals("x", source.next());
    assertNotNull(source.nextInt()); // weak
    assertEquals("x", source.nextInt());
    assertNotNull(source.readLine()); // weak
    assertEquals("x", source.readLine());
    assertNotNull(source.start()); // weak
    assertEquals("x", source.start());
    assertNotNull(source.open()); // weak
    assertEquals("x", source.open());
    assertNotNull(source.update()); // weak
    assertEquals("x", source.update());
    assertNotNull(source.borrow()); // weak
    assertEquals("x", source.borrow());
    assertNotNull(source.obtain()); // weak
    assertEquals("x", source.obtain());
    assertNotNull(source.lease()); // weak
    assertEquals("x", source.lease());
    assertNotNull(source.pull()); // weak
    assertEquals("x", source.pull());
    assertNotNull(source.exchange()); // weak
    assertEquals("x", source.exchange());
    assertNotNull(source.post("u")); // weak
    assertEquals("x", source.post("u"));
    assertNotNull(source.replace("k")); // weak
    assertEquals("x", source.replace("k"));
    assertNotNull(source.enqueue("k")); // weak
    assertEquals("x", source.enqueue("k"));
    assertNotNull(source.persist("k")); // weak
    assertEquals("x", source.persist("k"));
    assertNotNull(source.connect()); // weak
    assertEquals("x", source.connect());
    assertNotNull(source.getNextId()); // weak
    assertEquals("x", source.getNextId());
    assertNotNull(source.tryPoll()); // weak
    assertEquals("x", source.tryPoll());
    assertNotNull(source.doPoll()); // weak
    assertEquals("x", source.doPoll());
    assertNotNull(source.findAndModify("k")); // weak
    assertEquals("x", source.findAndModify("k"));
    assertNotNull(source.findOneAndReplace("k")); // weak
    assertEquals("x", source.findOneAndReplace("k"));
    assertNotNull(source.pollFirst()); // weak
    assertEquals("x", source.pollFirst());
    assertNotNull(source.createOrder()); // weak
    assertEquals("x", source.createOrder());
    assertNotNull(source.getAndIncrement()); // weak
    assertEquals("x", source.getAndIncrement());
  }

  void anAbsenceCheckReadsItAgain(Map<String, Object> cache, Runnable evict) {
    assertNotNull(cache.get("a"));
    evict.run();
    assertNull(cache.get("a"));
  }
}
