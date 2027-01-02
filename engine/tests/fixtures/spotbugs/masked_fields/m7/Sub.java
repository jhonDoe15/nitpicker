package m7; public class Sub extends Base {
 protected int blk;
 protected int fini;
 protected int lev2;
 protected int lam;
 protected int thisq;
 protected int both;
 protected int other;
 protected int ovl;
 protected int cond;
 protected int clin;
 protected int anon;
 protected int inh;
 protected int arg;
 protected int stat;
 protected int supc;

 { mblk(); } public void mblk() { blk = 1; }
 int zz = mfini(); public int mfini() { fini = 1; return 1; }
 Sub(int a) { la(); Runnable r = () -> mlam(); this.mthisq(); mboth(); movl(1); if (a > 0) mcond(); sm(this); new Object() { void k() { manon(); } }; marg(a); }
 Sub() { }
 public void la() { mlev2(); } public void mlev2() { lev2 = 1; }
 public void mlam() { lam = 1; }
 public void mthisq() { thisq = 1; }
 public void mboth() { both = 1; } public void callb() { mboth(); }
 public void mother() { other = 1; }
 public void movl(int a) { } public void movl(long a) { ovl = 1; }
 public void mcond() { cond = 1; }
 static { new Sub().mclin(); } public void mclin() { clin = 1; }
 public void manon() { anon = 1; }
 public void inhm() { inh = 1; }
 public void marg(int q) { arg = q; }
 public static void sm(Sub s) { s.stat = 1; }
 public void msupc() { supc = 1; }
}
class T { T(Sub s) { s.mother(); } }
class U extends Sub { U() { super(); msupc(); } }
