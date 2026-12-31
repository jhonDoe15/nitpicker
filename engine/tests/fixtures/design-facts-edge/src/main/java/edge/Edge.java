package edge;

import lombok.Getter;

@Getter
class Edge {
  private boolean ready;
  private boolean flags[];
  private int ßeta;
  private String kind = "";
  private char sign;
  private double small;

  void asserted(Edge other) {
    assert ready : other;
    labelled:
    while (ready) {
      continue labelled;
    }
  }

  int escapes() {
    if (kind.equals("\uD83D\uDE00")) {
      return 1;
    } else if (kind.equals("\u005cn")) {
      return 2;
    } else if (kind.equals("""
         x
          y""")) {
      return 3;
    } else if (kind.equals("""
      a \u000a  b""")) {
      return 4;
    }
    return 0;
  }

  int tiny() {
    if (small == 4.9e-324) {
      return 1;
    } else if (small == 1.4e-45f) {
      return 2;
    } else if (small == 1.0e-323) {
      return 3;
    } else if (small == 0.01) {
      return 4;
    }
    return 0;
  }

  int sameSubject(Holder holder) {
    if (holder.get(0x1).kind == K.A) {
      return 1;
    } else if (holder.get(1).kind == K.B) {
      return 2;
    }
    if (holder.pick("a" + "b").kind == K.A) {
      return 1;
    } else if (holder.pick(/* c */ "ab").kind == K.B) {
      return 2;
    }
    return 0;
  }
}
