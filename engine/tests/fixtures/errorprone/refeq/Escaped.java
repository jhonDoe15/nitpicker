package refeq;

/** A unicode escape can spell the operator: javac sees `==` where the engine sees text. */
class Escaped {
  boolean escapedOperator(Escaped a, Escaped b) {
    return a \u0021\u003d b;
  }
}
