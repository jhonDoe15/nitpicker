package p;

import static org.assertj.core.api.Assertions.assertThat;

import java.util.List;

class WeakChains {
  enum State {
    DONE
  }

  interface Service {
    List<String> list();

    String first();

    String second();

    int count();
  }

  private static final String EXPECTED_TEXT = "done";
  private final List<String> fixtureList = List.of("a", "b");
  private Service service;

  void acceptedChains(String paramExpected) {
    List<String> items = service.list();
    String text = service.first();
    assertThat(items).hasSize(2).isNotNull();
    assertThat(items).isNotNull().hasSize(2);
    assertThat(items).containsExactly("a", "b").isNotNull();
    assertThat(items).isNotNull().containsExactly("a", "b");
    assertThat(items).hasSize(2).isNotEmpty();
    assertThat(items).isNotEmpty().hasSize(2);
    assertThat(items).isEqualTo(List.of("a", "b")).isNotNull();
    assertThat(items).isEqualTo(fixtureList).isNotNull();
    assertThat(items).hasSizeGreaterThan(1).isNotNull();
    assertThat(items.size()).isEqualTo(2).isPositive();
    assertThat(items.size()).isGreaterThan(1).isNotZero();
    assertThat(text).isEqualTo("done").isNotNull();
    assertThat(text).isEqualTo(EXPECTED_TEXT).isNotBlank();
    assertThat(text).isEqualTo(paramExpected).isNotNull();
    assertThat(text).isEqualTo(State.DONE).isNotNull();
    String expectedLocal = "done";
    assertThat(text).isEqualTo(expectedLocal).isNotNull();
    String checked = service.second();
    assertThat(checked).isEqualTo("done");
    assertThat(text).isEqualTo(checked).isNotNull();
  }

  void reportedWeakChains() {
    List<String> items = service.list();
    String first = service.first();
    String other = service.second();
    List<String> otherList = service.list();
    assertThat(items).isNotNull();
    assertThat(items).isNotNull().isNotEmpty();
    assertThat(items).as("items").isNotNull();
    assertThat(items).isNotNull().as("items");
    assertThat(items).hasSizeGreaterThan(0).isNotNull();
    assertThat(items).hasSizeGreaterThanOrEqualTo(1).isNotEmpty();
    assertThat(items.size()).isPositive().isNotZero();
    assertThat(items.size()).isGreaterThan(0).isNotEqualTo(0);
    assertThat(first).isEqualTo(service.second()).isNotNull();
    assertThat(first).isNotNull().isEqualTo(service.second());
    assertThat(first).isEqualTo(other).isNotNull();
    assertThat(first).isNotNull().isEqualTo(other);
    assertThat(items).hasSize(otherList.size()).isNotNull();
    assertThat(items).hasSameSizeAs(otherList).isNotNull();
    assertThat(service.count() >= 1).isTrue().isNotNull();
  }
}
