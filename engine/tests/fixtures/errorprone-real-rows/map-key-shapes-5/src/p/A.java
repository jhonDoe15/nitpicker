package p;
import java.util.*;
import org.jspecify.annotations.Nullable;
public class A {
  void take(Integer x) {}
  void takeO(Object x) {}
  void takeL(Long x) {}
  void takeS(String s) {}
  Integer r1(boolean z, @Nullable Integer n) { return z ? n : 0; }
  Integer r2(boolean z, @Nullable Integer n) { return z ? n : Integer.valueOf(0); }
  Integer r3(boolean z, @Nullable Integer n) { return z ? 0 : null; }
  Object r4(boolean z, @Nullable Integer n) { return z ? n : 0; }
  Object r5(boolean z, @Nullable Integer n) { return z ? n : 0L; }
  Object r6(boolean z, @Nullable Integer n) { return z ? n : "s"; }
  Integer r7(boolean z, @Nullable Integer n) { return z ? (n) : 0; }
  Integer r8(int k, @Nullable Integer n) { return switch (k) { case 1 -> n; default -> 0; }; }
  Integer r9(int k, @Nullable Integer n) { return switch (k) { case 1 -> n; default -> Integer.valueOf(0); }; }
  Object r10(int k, @Nullable Integer n) { return switch (k) { case 1 -> n; default -> 0; }; }
  Object r11(int k, @Nullable Integer n) { return switch (k) { case 1 -> n; default -> null; }; }
  Double r12(boolean z, @Nullable Integer n) { return z ? n : 0.0; }
  Object r13(boolean z, @Nullable Integer n) { return z ? n : 0.0; }
  Object r14(boolean z, @Nullable Integer n, @Nullable Long l) { return z ? n : l; }
  Object r15(boolean z, @Nullable Integer n) { return z ? n : (Integer) null; }
  Object r16(boolean z, @Nullable Character n) { return z ? n : 'c'; }
  Object r17(boolean z, @Nullable Byte n) { return z ? n : (byte) 1; }
  Object r18(boolean z, @Nullable Boolean n) { return z ? n : false; }
  Object r19(boolean z, @Nullable Boolean n) { return z ? n : Boolean.FALSE; }
  Object r20(boolean z, @Nullable Integer n, int i) { return z ? n : i; }
  Object r21(boolean z, @Nullable String n) { return z ? n : ""; }
  void m(boolean z, @Nullable Integer n, @Nullable Long l, int i) {
    take(z ? n : 0);
    takeO(z ? n : 0);
    take(z ? n : i);
    takeL(z ? l : 0L);
    takeL(z ? n : 0L);
    takeO(z ? l : 0);
    takeS(z ? null : "s");
    take(z ? n : null);
  }
}
