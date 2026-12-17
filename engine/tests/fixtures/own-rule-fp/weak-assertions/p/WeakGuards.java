package p;

import static org.assertj.core.api.Assertions.assertThat;
import static org.hamcrest.MatcherAssert.assertThat;
import static org.hamcrest.Matchers.empty;
import static org.hamcrest.Matchers.equalTo;
import static org.hamcrest.Matchers.greaterThan;
import static org.hamcrest.Matchers.hasSize;
import static org.hamcrest.Matchers.is;
import static org.hamcrest.Matchers.not;
import static org.hamcrest.Matchers.notNullValue;
import static org.junit.jupiter.api.Assertions.assertAll;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertNotEquals;
import static org.junit.jupiter.api.Assertions.assertNotNull;
import static org.junit.jupiter.api.Assertions.assertNull;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.util.List;
import java.util.Optional;

class WeakGuards {
  interface Item {
    String name();

    String status();
  }

  interface Result {
    int count();

    String state();

    boolean isActive();

    boolean isCancelled();

    String error();

    List<Item> items();
  }

  interface Response {
    Result getBody();
  }

  interface Service {
    Result run();

    Response fetch();

    List<Item> list();

    Optional<String> find();
  }

  static class Holder {
    Result value;
  }

  private Service service;
  private Result fr;

  void acceptedGuards() {
    Result r = service.run();
    assertNotNull(r);
    assertEquals(3, r.count());
    assertEquals("done", r.state());

    Result r2 = service.run();
    assertNotNull(r2, "result present");
    assertThat(r2.state()).isEqualTo("done");

    Result r3 = service.run();
    org.junit.Assert.assertNotNull("result present", r3);
    org.junit.Assert.assertEquals("result count", 3, r3.count());

    Result r4 = service.run();
    assertThat(r4).isNotNull();
    assertTrue(r4.count() == 3);

    Result r5 = service.run();
    assertNotNull(r5);
    assertTrue("done".equals(r5.state()));

    Result r6 = service.run();
    assertNotNull(r6);
    assertTrue(r6.isActive());

    Result r7 = service.run();
    assertNotNull(r7);
    assertFalse(r7.isCancelled());

    Result r8 = service.run();
    assertNotNull(r8);
    assertNull(r8.error());

    Result r9 = service.run();
    assertNotNull(r9);
    assertAll(() -> assertEquals(3, r9.count()), () -> assertEquals("done", r9.state()));

    Response resp = service.fetch();
    assertNotNull(resp);
    Result body = resp.getBody();
    assertNotNull(body);
    String state = body.state();
    assertEquals("done", state);

    List<Item> items = service.list();
    assertFalse(items.isEmpty());
    assertEquals("alpha", items.get(0).name());

    List<Item> items2 = service.list();
    assertTrue(items2.size() > 0);
    assertThat(items2).hasSize(2);

    List<Item> items3 = service.list();
    assertNotEquals(0, items3.size());
    assertThat(items3).containsExactly("a");

    List<Item> items4 = service.list();
    assertThat(items4).isNotEmpty();
    Item first = items4.get(0);
    assertEquals("alpha", first.name());

    List<Item> items5 = service.list();
    assertThat(items5.size()).isPositive();
    assertEquals(2, items5.size());

    List<Item> items6 = service.list();
    assertThat(items6, not(empty()));
    assertThat(items6, hasSize(2));

    Result r10 = service.run();
    assertThat(r10, notNullValue());
    assertThat(r10.state(), equalTo("done"));

    Result r11 = service.run();
    assertThat(r11, is(notNullValue()));
    assertThat(r11.count(), is(3));

    List<Item> items7 = service.list();
    assertFalse(items7.isEmpty());
    for (Item item : items7) {
      assertEquals("ok", item.status());
    }
  }

  void reportedWeakGuards(boolean flag) {
    Result timer = service.run();
    assertNotNull(timer);
    assertTrue(timer.count() >= 1);

    Result onlyWeakAssertJ = service.run();
    assertNotNull(onlyWeakAssertJ);
    assertThat(onlyWeakAssertJ.count()).isPositive();

    Result onlyWeakBound = service.run();
    assertNotNull(onlyWeakBound);
    assertThat(onlyWeakBound.count()).isGreaterThanOrEqualTo(1);

    Result onlyNotNullThenNonEmpty = service.run();
    assertNotNull(onlyNotNullThenNonEmpty);
    assertFalse(onlyNotNullThenNonEmpty.items().isEmpty());

    Optional<String> opt = service.find();
    assertNotNull(opt);
    assertTrue(opt.isPresent());

    Result onlyMessageRef = service.run();
    Result other = service.run();
    assertNotNull(onlyMessageRef);
    assertEquals(3, other.count(), "for " + onlyMessageRef);

    Result reassigned = service.run();
    assertNotNull(reassigned);
    reassigned = service.run();
    assertEquals(3, reassigned.count());

    Result afterExact = service.run();
    assertEquals(3, afterExact.count());
    assertNotNull(afterExact);

    Result conditional = service.run();
    assertNotNull(conditional);
    if (flag) {
      assertEquals(3, conditional.count());
    }

    Result tautology = service.run();
    assertNotNull(tautology);
    assertEquals(tautology, tautology);

    Result weakAnd = service.run();
    assertNotNull(weakAnd);
    assertTrue(weakAnd != null && weakAnd.count() >= 1);

    Result hamcrestWeak = service.run();
    assertThat(hamcrestWeak, notNullValue());
    assertThat(hamcrestWeak.count(), is(greaterThan(0)));

    Result derivedReassigned = service.run();
    assertNotNull(derivedReassigned);
    String state = derivedReassigned.state();
    state = "override";
    assertEquals("override", state);
  }

  void reportedScopeGuards(boolean flag, int mode, List<Item> source) {
    Result inFor = service.run();
    assertNotNull(inFor);
    for (int i = 0; i < 2; i++) {
      assertEquals(3, inFor.count());
    }

    Result inWhile = service.run();
    assertNotNull(inWhile);
    while (flag) {
      assertEquals(3, inWhile.count());
      flag = false;
    }

    Result inDo = service.run();
    assertNotNull(inDo);
    do {
      assertEquals(3, inDo.count());
    } while (flag);

    Result inSwitch = service.run();
    assertNotNull(inSwitch);
    switch (mode) {
      case 1:
        assertEquals(3, inSwitch.count());
        break;
      default:
        break;
    }

    Result inArrow = service.run();
    assertNotNull(inArrow);
    switch (mode) {
      case 1 -> assertEquals(3, inArrow.count());
      default -> { }
    }

    Result inLambda = service.run();
    assertNotNull(inLambda);
    Runnable later = () -> assertEquals(3, inLambda.count());

    Result inAnonymous = service.run();
    assertNotNull(inAnonymous);
    Runnable anonymous = new Runnable() {
      public void run() {
        assertEquals(3, inAnonymous.count());
      }
    };

    Result inLocalClass = service.run();
    assertNotNull(inLocalClass);
    class Checker {
      void check() {
        assertEquals(3, inLocalClass.count());
      }
    }

    Result inGuardedTry = service.run();
    assertNotNull(inGuardedTry);
    try {
      assertEquals(3, inGuardedTry.count());
    } catch (IllegalStateException e) {
      throw e;
    }

    Result twoCalls = service.run();
    assertNotNull(service.run());
    assertEquals(3, service.run().count());

    Response resp2 = service.fetch();
    assertNotNull(resp2.getBody());
    assertEquals("done", resp2.getBody().state());

    fr = service.run();
    assertNotNull(this.fr);
    this.fr = service.run();
    assertEquals(3, this.fr.count());

    Holder h = new Holder();
    h.value = service.run();
    assertNotNull(h.value);
    h.value = service.run();
    assertEquals(3, h.value.count());
  }
}
