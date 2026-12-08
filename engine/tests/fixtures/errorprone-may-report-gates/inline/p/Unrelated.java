package p;

class Unrelated {
  void call(lib.Other other) {
    other.stale("x");
  }
}
