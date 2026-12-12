package u;

import lib.Checks;
import org.jspecify.annotations.Nullable;

public class Checked {
  @Nullable String field;
  @Nullable Checked next;

  @Nullable String find() { return field; }

  int state(@Nullable String text) {
    Checks.state(text != null, "text");
    return text.length();
  }

  int stateNot(@Nullable String text) {
    Checks.state(!(text == null), "text");
    return text.length();
  }

  int stateBoth(@Nullable String a, @Nullable String b) {
    Checks.state(a != null && b != null, "both");
    return a.length() + b.length();
  }

  int stateEither(@Nullable String a, @Nullable String b) {
    Checks.state(a != null || b != null, "either");
    return a.length() + b.length();
  }

  int stateMessage(@Nullable String text) {
    Checks.state(text != null, text.trim());
    return text.length();
  }

  int stateVarargs(@Nullable String text) {
    Checks.stateOf(text != null);
    Checks.stateOf(text != null, "a", text.trim());
    return text.length();
  }

  int stateField() {
    Checks.state(field != null, "field");
    return field.length();
  }

  int stateChain() {
    Checks.state(next != null && next.field != null, "chain");
    return next.field.length();
  }

  int stateCall() {
    Checks.state(find() != null, "call");
    return find().length();
  }

  int stateOk(@Nullable String text) {
    Checks.state(Checks.hasText(text), "text");
    return text.length();
  }

  int stateOpaque(@Nullable String text) {
    Checks.state(Checks.ok(text), "text");
    return text.length();
  }

  int stateFalse(@Nullable String text) {
    Checks.state(false, "never");
    return text.length();
  }

  int stateTrue(@Nullable String text) {
    Checks.state(true, "always");
    return text.length();
  }

  int stateFlag(@Nullable String text, boolean flag) {
    boolean present = text != null;
    Checks.state(present, "flag");
    return text.length();
  }

  int refuse(@Nullable String text) {
    Checks.refuse(text == null, "text");
    return text.length();
  }

  int refuseWrong(@Nullable String text) {
    Checks.refuse(text != null, "text");
    return text.length();
  }

  int notNull(@Nullable String text) {
    Checks.notNull(text, "text");
    return text.length();
  }

  int notNullField() {
    Checks.notNull(field, "field");
    return field.length();
  }

  int notNullCall() {
    Checks.notNull(find(), "call");
    return find().length();
  }

  int notNullCast(@Nullable Object value) {
    Checks.notNull((String) value, "cast");
    return value.hashCode();
  }

  int isNull(@Nullable String text) {
    Checks.isNull(text, "text");
    return text.length();
  }

  int both(@Nullable String a, @Nullable String b) {
    Checks.both(a, b);
    return a.length() + b.length();
  }

  int middle(@Nullable String a, @Nullable String b) {
    Checks.middle(a, b, "m");
    return a.length() + b.length();
  }

  int fail(@Nullable String text) {
    if (text == null) {
      Checks.fail("missing");
    }
    return text.length();
  }

  String failReturn(@Nullable String text) {
    if (text == null) {
      Checks.stop();
    }
    return text;
  }

  int failThen(@Nullable String text) {
    Checks.fail("always");
    return text.length();
  }

  int wrongCount(@Nullable String text) {
    Checks.wrongCount(text != null, "text");
    return text.length();
  }

  int when(@Nullable String text, boolean on) {
    Checks.when(true, text);
    int first = text.length();
    return first;
  }

  int whenOff(@Nullable String text, boolean on) {
    Checks.when(on, text);
    return text.length();
  }

  int whenFalse(@Nullable String text) {
    Checks.when(false, text);
    return text.length();
  }

  int either(@Nullable String text) {
    Checks.either(text != null, false);
    return text.length();
  }

  int hasText(@Nullable String text) {
    if (Checks.hasText(text)) {
      return text.length();
    }
    return text.length();
  }

  int notHasText(@Nullable String text) {
    if (!Checks.hasText(text)) {
      return 0;
    }
    return text.length();
  }

  int isEmpty(@Nullable String text) {
    if (Checks.isEmpty(text)) {
      return text.length();
    }
    return text.length();
  }

  int same(@Nullable String text) {
    if (Checks.same(text == null)) {
      return 0;
    }
    return text.length();
  }

  int kept(@Nullable String text) {
    if (Checks.kept(text != null)) {
      return text.length();
    }
    return text.length();
  }

  int absent(@Nullable String text) {
    if (Checks.absent(text)) {
      return 0;
    }
    return text.length();
  }

  int equal(@Nullable String a, @Nullable String b) {
    if (Checks.equal(a, b)) {
      return a.length() + b.length();
    }
    return 0;
  }

  int equalKnown(@Nullable String a, String b) {
    if (Checks.equal(a, b)) {
      return a.length();
    }
    return 0;
  }

  int spaced(@Nullable String text) {
    Checks.spaced(text != null, "text");
    return text.length();
  }

  int broken(@Nullable String text) {
    Checks.broken(text != null, "text");
    return text.length();
  }

  int ternary(@Nullable String text) {
    return Checks.hasText(text) ? text.length() : 0;
  }

  int and(@Nullable String a, @Nullable String b) {
    if (Checks.hasText(a) && Checks.hasText(b)) {
      return a.length() + b.length();
    }
    return 0;
  }

  Runnable lambda(@Nullable String text) {
    return () -> {
      Checks.notNull(text, "text");
      text.length();
    };
  }

  int loop(@Nullable String text) {
    int total = 0;
    while (total < 3) {
      Checks.state(text != null, "loop");
      total += text.length();
    }
    return total;
  }

  int caught(@Nullable String text) {
    try {
      Checks.notNull(text, "text");
      return text.length();
    } catch (RuntimeException e) {
      return text.length();
    }
  }

  int stateCaught(@Nullable String text) {
    try {
      Checks.state(text != null, "text");
      return text.length();
    } catch (RuntimeException e) {
      return text.length();
    }
  }

  @lib.Contract("null, _ -> fail")
  static void own(@Nullable Object value, String message) {}

  @lib.Contract("false -> fail")
  static void ownState(boolean holds) {}

  int ownCheck(@Nullable String text, @Nullable String other) {
    own(text, "text");
    ownState(other != null);
    return text.length() + other.length();
  }

  int flipped(@Nullable String text) {
    if (Checks.flip(text == null)) {
      return text.length();
    }
    return text.length();
  }

  int flopped(@Nullable String text) {
    Checks.flop(text != null);
    return text.length();
  }

  int mirrored(@Nullable String text) {
    if (Checks.kept(text != null)) {
      return 0;
    }
    return text.length();
  }

  int carried(@Nullable String text) {
    if (Checks.plain(text != null)) {
      return text.length();
    }
    return 0;
  }

  int stored(@Nullable String text) {
    boolean known = Checks.plain(text != null);
    return known ? 0 : text.length();
  }
}
