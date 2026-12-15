package e;

import static org.assertj.core.api.Assertions.assertThat;

class PriceTest {
  static class Price {
    @Override public boolean equals(Object o) { return o instanceof Price; }
    @Override public int hashCode() { return 1; }
  }

  void contract(Price price) {
    assertThat(price.equals("10.00")).isFalse();
    assertThat(price.equals("10.00")).as("foreign").isFalse();
    assertThat(price.equals("10.00")).isTrue();
    boolean same = price.equals("10.00");
  }

  boolean ids(Integer small, Long large) { return small.equals(large); }
}
