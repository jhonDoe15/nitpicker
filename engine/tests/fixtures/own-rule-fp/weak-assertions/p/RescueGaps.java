package p;

import static org.assertj.core.api.Assertions.assertThat;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertNotNull;
import static org.junit.jupiter.api.Assertions.assertTrue;

class RescueGaps {
  interface Result {
    int count();

    String state();

    boolean isActive();
  }

  interface Service {
    Result run();
  }

  private Service service;
  private Result fr;

  void confirmedThroughEitherSpellingOfAField(Result other) {
    assertNotNull(fr);
    assertEquals(3, this.fr.count());

    assertNotNull(this.fr);
    assertEquals(3, fr.count());

    Result exactOperand = service.run();
    assertNotNull(exactOperand);
    assertTrue(other.isActive() && exactOperand.count() == 3);

    Result nested = service.run();
    assertNotNull(nested);
    assertThat(nested.count() == 3 && other.isActive()).isTrue();
  }

  void localShadowingTheField() {
    Result fr = service.run();
    assertNotNull(fr);
    assertEquals(3, this.fr.count());
  }

  void exactOperandIgnoresTheSubject(Result other) {
    Result unused = service.run();
    assertNotNull(unused);
    assertTrue(unused.count() > 0 && other.isActive());

    Result chained = service.run();
    assertNotNull(chained);
    assertThat(chained.count() > 0 && other.isActive()).isTrue();
  }

  void comparedWithItself(Result given) {
    Result same = service.run();
    assertNotNull(same);
    assertTrue(same.count() == same.count());

    assertThat(given).isNotNull().isEqualTo(given);
  }
}
