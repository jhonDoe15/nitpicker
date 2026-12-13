package p;
import java.util.*;
public class W {
  static void foo() {} static int bar() { return 1; }
  void m1(int k, int j) {
    var r = switch (k) { case 1 -> { switch (j) { case 1 -> foo(); default -> bar(); } yield E.A; } default -> E.B; };
    switch (r) { case A -> foo(); case B -> foo(); case C -> foo(); }
  }
  void m2(int k) {
    var r = switch (k) { case 1 -> E.A; default -> throw new IllegalStateException(); };
    switch (r) { case A -> foo(); case B -> foo(); case C -> foo(); }
  }
  void m3(int k) {
    var r = switch (k) { case 1 -> E.A; default -> { yield E.B; } };
    switch (r) { case A -> foo(); case B -> foo(); case C -> foo(); }
  }
  void m4(int k) {
    var r = switch (k) { case 1 -> E.A; default -> null; };
    switch (r) { case A -> foo(); case B -> foo(); case C -> foo(); }
  }
  void m5(int k) {
    var r = switch (k) { case 1 -> E.A; default -> (E.B); };
    switch (r) { case A -> foo(); case B -> foo(); case C -> foo(); }
  }
  void m6(int k, boolean z) {
    var r = switch (k) { case 1 -> E.A; default -> z ? E.B : E.C; };
    switch (r) { case A -> foo(); case B -> foo(); case C -> foo(); }
  }
  void m7(int k, boolean z) {
    var r = switch (k) { case 1 -> E.A; default -> { yield E.C; } };
    switch (r) { case A -> foo(); case B -> foo(); case C -> foo(); }
  }
  void m8(int k, boolean z) {
    var r = switch (k) { case 1: yield E.A; default: yield E.D; };
    switch (r) { case A -> foo(); case B -> foo(); case C -> foo(); }
  }
  void m9(int k, boolean z) {
    var r = switch (k) { case 1 -> E.A; default -> switch (z ? 1 : 0) { case 1 -> E.B; default -> E.C; }; };
    switch (r) { case A -> foo(); case B -> foo(); case C -> foo(); }
  }
  void m10(int k, boolean z) {
    var r = switch (k) { case 1 -> E.A; default -> switch (z ? 1 : 0) { case 1 -> 1; default -> 2; }; };
  }
  void m11(int k, boolean z) {
    final var r = switch (k) { case 1 -> E.A; default -> E.D; };
    switch (r) { case A -> foo(); case B -> foo(); case C -> foo(); }
  }
  void m12(int k, boolean z) {
    var r = (switch (k) { case 1 -> E.A; default -> E.D; });
    switch (r) { case A -> foo(); case B -> foo(); case C -> foo(); }
  }
  void m13(int k, boolean z) {
    E r = switch (k) { case 1 -> E.A; default -> E.D; };
    switch (r) { case A -> foo(); case B -> foo(); case C -> foo(); }
  }
  void m14(int k, boolean z) {
    var r = switch (k) { case 1 -> E.A; default -> E.D; };
    var q = r;
    switch (q) { case A -> foo(); case B -> foo(); case C -> foo(); }
  }
  void m15(int k, boolean z) {
    var r = switch (k) { case 1 -> E.A; default -> E.D; };
    switch (r) { case A -> foo(); case B -> foo(); case C -> foo(); }
  }
  void m16(int k, boolean z, Object o) {
    var r = switch (o) { case String s -> E.A; default -> E.D; };
    switch (r) { case A -> foo(); case B -> foo(); case C -> foo(); }
  }
  void m17(int k, boolean z) {
    for (var r = switch (k) { case 1 -> E.A; default -> E.D; }; r != null; r = null) {
    switch (r) { case A -> foo(); case B -> foo(); case C -> foo(); } }
  }
  void m18(int k) {
    var r = switch (k) { case 1 -> W.get(); default -> W.get(); };
    switch (r) { case A -> foo(); case B -> foo(); case C -> foo(); }
  }
  static <T> T gen() { return null; }
  static E get() { return E.A; }
  void m19(int k) {
    var r = switch (k) { case 1 -> W.<E>gen(); default -> W.<E>gen(); };
    switch (r) { case A -> foo(); case B -> foo(); case C -> foo(); }
  }
}
