package shop.asserting;

import static org.junit.Assert.fail;

import lombok.SneakyThrows;

class Failing {
  @SneakyThrows
  void check(String text) {
    text.trim();
    fail();
  }
}
