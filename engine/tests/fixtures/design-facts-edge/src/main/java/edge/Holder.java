package edge;

enum K {
  A,
  B
}

class Holder {
  K kind;

  Holder get(int at) {
    return this;
  }

  Holder pick(String name) {
    return this;
  }
}
