package nullflow;

import java.util.List;

/** BadInstanceof: the message says "non-null" only where the nullness analysis knows the operand is not null. */
class Instances {
  static final Object CONSTANT = "c";
  CharSequence field;

  boolean parameter(String s) {
    return s instanceof CharSequence;
  }

  boolean created() {
    String s = new String("x");
    return s instanceof CharSequence;
  }

  boolean dereferenced(String s) {
    s.length();
    return s instanceof CharSequence;
  }

  boolean checked(String s) {
    if (s != null) {
      return s instanceof CharSequence;
    }
    return !(s instanceof CharSequence);
  }

  boolean literal() {
    return "x" instanceof CharSequence;
  }

  boolean fieldRead() {
    return field instanceof CharSequence;
  }

  boolean element(List<String> all) {
    return all.get(0) instanceof CharSequence;
  }

  boolean reassigned(String s, String t) {
    s = t.trim();
    return s instanceof CharSequence;
  }

  boolean loopVariable(List<String> all) {
    for (String each : all) {
      if (each instanceof CharSequence) {
        return true;
      }
    }
    return false;
  }

  boolean pattern(String s) {
    return s instanceof CharSequence c && c.length() > 0;
  }

  boolean concatenated(String s) {
    return (s + "x") instanceof CharSequence;
  }
}
