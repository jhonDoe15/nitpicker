package p;

class D5Own {
  static class Builder {
    Builder z() { return this; }
    Thing build() { return null; }
  }

  static final Thing OWN = new Builder().z().z().z().z().z().z().z().z().z().build();
}
