package p;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertNotNull;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.util.Map;

class HandedToACheck {
  record Token(String subject, long expiry) {}

  interface Issuer {
    Token issue();
  }

  private void assertClaims(String subject, Token token) {
    assertEquals(subject, token.subject());
    assertEquals(60L, token.expiry());
  }

  private void checkToken(Token token) {
    assertClaims("ada", token);
  }

  private void inspect(Token token) {
    assertNotNull(token.subject()); // weak
  }

  private void show(Token token) {
    System.out.println(token);
  }

  void aCheckOfThisClassPinsIt(Issuer issuer) {
    Token token = issuer.issue();
    assertNotNull(token);
    assertClaims("ada", token);
  }

  void aCheckThatCallsAnotherCheck(Issuer issuer) {
    Token token = issuer.issue();
    assertNotNull(token);
    checkToken(token);
  }

  void aCheckOfAnotherClass(Issuer issuer) {
    Token token = issuer.issue();
    assertNotNull(token);
    TokenChecks.assertValid(token);
  }

  void aLookupIsHandedOver(Map<String, Token> tokens) {
    assertNotNull(tokens.get("ada"));
    assertClaims("ada", tokens.get("ada"));
  }

  void theValueIsTheExpectedSide(Issuer first, Issuer second) {
    Token expected = first.issue();
    assertNotNull(expected);
    assertEquals(expected.subject(), second.issue().subject());
  }

  void aCheckThatPinsNothing(Issuer issuer) {
    Token token = issuer.issue();
    assertNotNull(token); // weak
    inspect(token);
  }

  void aHelperThatChecksNothing(Issuer issuer) {
    Token token = issuer.issue();
    assertNotNull(token); // weak
    show(token);
  }

  void theCheckGetsAnotherValue(Issuer issuer) {
    Token token = issuer.issue();
    assertNotNull(token); // weak
    assertClaims("ada", issuer.issue());
  }

  void theCheckRunsOnlySometimes(Issuer issuer, boolean strict) {
    Token token = issuer.issue();
    assertNotNull(token); // weak
    if (strict) {
      assertClaims("ada", token);
    }
  }

  void onlyItsPresenceIsKnown(Map<String, Token> tokens) {
    assertNotNull(tokens.get("ada")); // weak
    assertTrue(tokens.containsKey("ada"));
  }
}
