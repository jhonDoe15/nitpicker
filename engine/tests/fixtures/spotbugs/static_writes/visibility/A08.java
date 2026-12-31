package visibility;
public class A08 { static int a; private static int b; static int c; static int d; static int e; static Object o; static Object o2;
 A08() { } public A08(int x) { }
 void pk() { a = 1; } // pkg
 private void pv() { b = 1; } // priv
 synchronized void sy() { c = 1; } // sync
 public void pu() { d = 1; } // pub
 protected void pr() { e = 1; } // prot
 public void nu() { if (o != null) o = null; } // nonnull
 public void nv() { if (o2 != null) { foo(); o2 = null; } } void foo() { } // nonnull2

}
