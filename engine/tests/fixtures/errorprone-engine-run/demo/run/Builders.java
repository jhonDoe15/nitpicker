package demo.run;

class Builders {
  <T extends Appendable> T into(T appendable) {
    return appendable;
  }

  String kept() {
    StringBuilder accum = new StringBuilder("Before ");
    Object same = into(accum);
    return accum.toString() + same;
  }

  String plain() {
    StringBuilder accum = new StringBuilder("Before ");
    return accum.toString();
  }
}
