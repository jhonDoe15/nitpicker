package p;

public class A {
  enum E { X, Y, Z }
  static int s;
  static int q() throws java.io.IOException, InterruptedException { return 0; }
  static char qc() throws java.io.IOException, InterruptedException { return 'a'; }
  static Integer qi() throws java.io.IOException, InterruptedException { return 0; }
  static E qe() throws java.io.IOException, InterruptedException { return E.X; }
  static F qf() throws java.io.IOException, InterruptedException { return F.X; }
  static void m() {}

  static void classicDense29() { m(); try { switch (q()) { case 1: case 2: case 3: break; } } catch (Exception e) { } }
  static void classicDense30() { m(); m(); try { switch (q()) { case 1: case 2: case 3: break; } } catch (Exception e) { } }
  static void classicLookup29() { m(); try { switch (q()) { case 1: case 1000: break; } } catch (Exception e) { } }
  static void classicLookup30() { m(); m(); try { switch (q()) { case 1: case 1000: break; } } catch (Exception e) { } }
  static void arrowTable29() { m(); try { switch (q()) { case 1, 2, 3 -> { } } } catch (Exception e) { } }
  static void arrowTable30() { m(); m(); try { switch (q()) { case 1, 2, 3 -> { } } } catch (Exception e) { } }
  static void arrowGoto29() { try { switch (q()) { case 1 -> m(); default -> m(); } } catch (Exception e) { } }
  static void arrowGoto30() { m(); try { switch (q()) { case 1 -> m(); default -> m(); } } catch (Exception e) { } }
  static void padded29() { s = 5; m(); try { switch (q()) { case 1: case 2: case 3: break; } } catch (Exception e) { } }
  static void padded30() { s = 5; m(); m(); try { switch (q()) { case 1: case 2: case 3: break; } } catch (Exception e) { } }
  static void inElse29(int k) { if (k > 0) { } else { try { switch (q()) { case 1: case 2: case 3: break; } } catch (Exception e) { } } }
  static void inElse30(int k) { if (k > 0) { m(); } else { try { switch (q()) { case 1: case 2: case 3: break; } } catch (Exception e) { } } }
  static void charSwitch29() { m(); try { switch (qc()) { case 'a': case 'b': case 'c': break; } } catch (Exception e) { } }
  static void charSwitch30() { m(); m(); try { switch (qc()) { case 'a': case 'b': case 'c': break; } } catch (Exception e) { } }
  static void boxed29() { m(); try { switch (qi()) { case 1: s = 0; break; } } catch (Exception e) { } }
  static void boxed30() { m(); m(); try { switch (qi()) { case 1: s = 0; break; } } catch (Exception e) { } }
  static void sameClassEnum29() { m(); try { switch (qe()) { case Y: s = 0; break; } } catch (Exception e) { } }
  static void sameClassEnum30() { m(); m(); try { switch (qe()) { case Y: s = 0; break; } } catch (Exception e) { } }
  static void switchMapEnum29() { m(); try { switch (qf()) { case Y: break; } } catch (Exception e) { } }
  static void switchMapEnum30() { m(); m(); try { switch (qf()) { case Y: break; } } catch (Exception e) { } }
  static void groupSlots29(int k) { m(); m(); try { switch (q()) { case 1: long a = 0; int b = 0; default: int d = 0; } } catch (Exception e) { } }
  static void groupSlots30(int k) { try { switch (q()) { case 1: long a = 0; int b = 0; break; default: int d = 0; } } catch (Exception e) { } }
}

