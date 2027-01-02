package m6; class Sub extends Base { Sub() { cx1(); cx2(); cx3(); cx4(); } Sub(int a) { cx4(); } void any() { cx2(); cx5(); px2(); }
 protected int pcall; private void cx1() { pcall = 1; }
 protected int pboth; private void cx2() { pboth = 1; }
 protected int pubctor; public void cx3() { pubctor = 1; }
 protected int p2ctor; private void cx4() { p2ctor = 1; }
 protected int pmeth; private void cx5() { pmeth = 1; }
 protected int pnever; private void cx6() { pnever = 1; }
 protected int lamm; Runnable lm() { return () -> { lamm = 1; }; }
 protected int pkgm; void px2() { pkgm = 1; }
 protected int initp; void init(int a) { initp = 1; }
 protected int initq; private void init(long a) { initq = 1; }
 protected int inits; void initStuff() { inits = 1; }
 protected int setup; void setUp() { setup = 1; }
 protected int setter; public void setSetter(int q) { setter = q; }
 protected int readObj; private void readObject(java.io.ObjectInputStream i) { readObj = 1; }
 protected int fin; protected void finalize() { fin = 1; }
 protected int clinitx; static { new Sub().clinitx = 1; }
 protected int statm; static void sm(Sub q) { q.statm = 1; }
 protected int other; void ot(Sub q) { q.other = 1; }
 protected int inctorother; Sub(Sub q) { q.inctorother = 1; }
 protected int fromother; 
 protected int fromothctor; 
}
