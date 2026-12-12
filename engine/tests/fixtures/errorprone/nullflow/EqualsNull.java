package nullflow;

/** EqualsBrokenForNull: an equals(Object) that reads a member of its parameter where the parameter may be null. */
class EqualsNull {
  static class Direct {
    int x;

    @Override
    public boolean equals(Object o) {
      return o.hashCode() == x;
    }

    @Override
    public int hashCode() {
      return x;
    }
  }

  static class Guarded {
    int x;

    @Override
    public boolean equals(Object o) {
      if (o == null) {
        return false;
      }
      return o.hashCode() == x;
    }

    @Override
    public int hashCode() {
      return x;
    }
  }

  static class ClassCompared {
    int x;

    @Override
    public boolean equals(Object o) {
      if (o.getClass() != getClass()) {
        return false;
      }
      return ((ClassCompared) o).x == x;
    }

    @Override
    public int hashCode() {
      return x;
    }
  }

  static class Cast {
    int x;

    @Override
    public boolean equals(Object o) {
      Cast other = (Cast) o;
      return other.x == x;
    }

    @Override
    public int hashCode() {
      return x;
    }
  }

  static class InstanceofFlag {
    int x;

    @Override
    public boolean equals(Object o) {
      final boolean same = o instanceof InstanceofFlag;
      if (same) {
        return ((InstanceofFlag) o).x == x;
      }
      return false;
    }

    @Override
    public int hashCode() {
      return x;
    }
  }

  static class InstanceofTest {
    int x;

    @Override
    public boolean equals(Object o) {
      if (!(o instanceof InstanceofTest)) {
        return false;
      }
      InstanceofTest that = (InstanceofTest) o;
      return that.x == x;
    }

    @Override
    public int hashCode() {
      return x;
    }
  }

  static class InLambda {
    int x;

    @Override
    public boolean equals(Object o) {
      java.util.function.IntSupplier read = () -> o.hashCode();
      return read.getAsInt() == x;
    }

    @Override
    public int hashCode() {
      return x;
    }
  }

  static class InAnonymousClass {
    int x;

    @Override
    public boolean equals(Object o) {
      if (o == null) {
        return false;
      }
      return new Object() {
        int read() {
          return o.hashCode();
        }
      }.read() == x;
    }

    @Override
    public int hashCode() {
      return x;
    }
  }

  static class AfterReassignment {
    int x;

    @Override
    public boolean equals(Object o) {
      Object other = o;
      if (other == null) {
        return false;
      }
      return other.hashCode() == x && o.hashCode() == x;
    }

    @Override
    public int hashCode() {
      return x;
    }
  }
}
