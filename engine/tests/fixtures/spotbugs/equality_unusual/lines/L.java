package lines;
class L { int a; }
class L1 extends L {
  public boolean equals(Object o) {
    a = 1;
    return false;
  }
}
class L2 extends L {
  public boolean equals(Object o) {
    switch (a) {
      case 1:
        return false;
      case 2:
        return false;
      default:
        return false;
    }
  }
}
class L3 extends L {
  public boolean equals(Object o) {
    try {
      a = 1;
      return
        true;
    } catch (RuntimeException e) {
      return true;
    }
  }
}
class L4 extends L {
  public boolean equals(Object o) {
    synchronized (this) { a = 1; }
    return false;
  }
}
class L5 extends L {
  @Override
  public boolean equals(Object o)
  {
    int b = 1;
    final boolean c =
      false;
    return c;
  }
}
class L6 extends L {
  public boolean equals(Object o) {
    try {
      return false;
    } finally {
    }
  }
}
class L7 extends L { record P(Object a, int b) {}
  public boolean equals(Object o) {
    switch (o) { case P(Object x, int b) -> { return false; } default -> { return false; } }
  }
}
class L8 extends L { record P(Object a) {}
  public boolean equals(Object o) {
    switch (o) { case P(Object x) -> { return false; } default -> { return false; } }
  }
}
