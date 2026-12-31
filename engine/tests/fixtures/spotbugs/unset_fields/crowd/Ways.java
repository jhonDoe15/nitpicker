package crowd;

@interface Nullable { }
class LockThenRead { String ab3; int k; void m() { synchronized (ab3) { k++; } ab3.length(); } int k() { return k; } }
class LockAround { String ab4; void m() { synchronized (ab4) { ab4.length(); } } }
class MaybeHeld { MaybeHeld ab5; void m(MaybeHeld y, boolean c) { MaybeHeld z = null; if (c) z = y.ab5; z.hashCode(); } }
class BothArms { BothArms ab6; void m(BothArms y, boolean c) { BothArms z; if (c) z = y.ab6; else z = y.ab6; z.hashCode(); } }
class Replaced { Replaced ab7; void m(Replaced y, boolean c) { Replaced z = y.ab7; if (c) z = y; z.hashCode(); } }
class InArm { InArm ab8; void m(InArm y, boolean c) { InArm z = y; if (c) { z = y.ab8; z.hashCode(); } } }
class DoLoop { DoLoop ab9; void m(DoLoop y, boolean c) { DoLoop z = y; do { z = y.ab9; } while (c); z.hashCode(); } }
class TryLeaves { TryLeaves ab10; void m(TryLeaves y) { TryLeaves z = y; try { z = y.ab10; } catch (RuntimeException e) { return; } z.hashCode(); } }
class TryGoesOn { TryGoesOn ab11; void m(TryGoesOn y) { TryGoesOn z = y; try { z = y.ab11; } catch (RuntimeException e) { } z.hashCode(); } }
class ElseLeaves { ElseLeaves ab12; void m(ElseLeaves y, boolean c) { ElseLeaves z = y; if (c) { z = y.ab12; } else { return; } z.hashCode(); } }
class SwitchLeaves { SwitchLeaves ab13; void m(SwitchLeaves y, int c) { SwitchLeaves z = y; switch (c) { case 1: z = y.ab13; break; default: return; } z.hashCode(); } }
class SwitchGoesOn { SwitchGoesOn ab14; void m(SwitchGoesOn y, int c) { SwitchGoesOn z = y; switch (c) { case 1: z = y.ab14; break; default: break; } z.hashCode(); } }
class NextWhile { NextWhile next15; void m(NextWhile y) { while (y != null) { y = y.next15; } y.hashCode(); } }
class NextFor { NextFor next16; void m(NextFor y) { for (NextFor z = y; z != null; z = z.next16) { z.hashCode(); } y.hashCode(); } }
class NextLoop { NextLoop next17; int k; void m(NextLoop y) { NextLoop s = y; while (s != null) { s.k++; s = s.next17; } } int k() { return k; } }
class FinalNull { final Object fn18 = null; void m() { if (fn18 == null) System.gc(); } }
class FinalNullRead { final String fn19 = null; void m() { fn19.length(); } }
class PlainNull { Object fn20 = null; void m() { if (fn20 == null) System.gc(); } }
class NullableNull { @Nullable String fn21 = null; void m() { fn21.length(); } }
class NullableFinalNull { @Nullable final String fn22 = null; void m() { fn22.length(); } }
class DeprecatedNull { @Deprecated String fn23 = null; void m() { fn23.length(); } }
class InnerGives { String sa24; Object r() { return sa24; } class In { In(String a) { InnerGives.this.sa24 = InnerGives.this.sa24; } } }
class OwnCopy { String sa25; Object r() { return sa25; } OwnCopy(String a) { sa25 = sa25; } }
class LongArray { long[] la26; long m() { return la26[0]; } }
class IntArray { int[] ia; int m() { return ia[0]; } }
class DoubleArray { double[] da; double m() { return da[0]; } }
class ObjectArray { Object[] oa; Object m() { return oa[0]; } }
class LongStore { long[] la30; void m() { la30[0] = 1; } }
class ArrayLength { long[] la31; int m() { return la31.length; } }
class InitFirst { String sa32; InitFirst() { sa32.trim(); } InitFirst(int i) { this(); sa32.isEmpty(); } String fa = sa32.concat("a"); Object fa() { return fa; } }
