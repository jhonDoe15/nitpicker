package p;

import static org.junit.jupiter.api.Assertions.assertEquals;

final class TokenChecks {
  private TokenChecks() {}

  static void assertValid(HandedToACheck.Token token) {
    assertEquals("ada", token.subject());
  }
}
