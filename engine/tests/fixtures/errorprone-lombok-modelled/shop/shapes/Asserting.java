package shop.shapes;

import static org.junit.Assert.assertEquals;
import static org.junit.Assert.fail;

import lombok.SneakyThrows;

class Asserting {
  @SneakyThrows
  void equal(int a) {
    assertEquals(1, a);
    System.out.println(a);
  }

  @SneakyThrows(Exception.class)
  void narrow(String text) {
    text.trim();
    fail();
  }

  @SneakyThrows({Exception.class, Error.class})
  void outer(String text) {
    assertEquals("a", text);
  }

  @SneakyThrows(Error.class)
  void notLast(String text) {
    fail();
    System.out.println(text);
  }

  @SneakyThrows
  void inLambda() {
    Runnable run = () -> assertEquals(1, 2);
    run.run();
  }

  @SneakyThrows
  void checked(String text) {
    text.trim();
    assertEquals("a", text);
  }
}
