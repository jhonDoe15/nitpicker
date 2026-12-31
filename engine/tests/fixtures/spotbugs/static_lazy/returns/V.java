package returns;
class V { static int f; static synchronized void sy() { }
 static O x0; static void z0(O p, O q, java.util.List<O> l) { if(x0!=null)return;O y=in();if(y==null)return;x0=new O(); } // if(X!=null)return;O y=in();if(y==null)return;X=new O();
 static O x1; static void z1(O p, O q, java.util.List<O> l) { if(x1!=null)return;O y=in();if(y==null)return;x1=O.of(); } // if(X!=null)return;O y=in();if(y==null)return;X=O.of();
 static O x2; static void z2(O p, O q, java.util.List<O> l) { if(x2!=null)return;O y=in();if(y==null)return;y.touch();x2=y; } // if(X!=null)return;O y=in();if(y==null)return;y.touch();X=y;
 static O x3; static void z3(O p, O q, java.util.List<O> l) { if(x3!=null)return;O y=in();if(y!=null){y.touch();return;}x3=O.of(); } // if(X!=null)return;O y=in();if(y!=null){y.touch();return;}X=O.of();
 static O x4; static void z4(O p, O q, java.util.List<O> l) { if(x4!=null)return;in();if(f==1)return;if(f==2)return;x4=O.of(); } // if(X!=null)return;in();if(f==1)return;if(f==2)return;X=O.of();
 static O x5; static void z5(O p, O q, java.util.List<O> l) { if(x5==null){O y=in();if(y==null)return;x5=O.of();} } // if(X==null){O y=in();if(y==null)return;X=O.of();}
 static O x6; static void z6(O p, O q, java.util.List<O> l) { if(x6==null){if(f==1)return;x6=O.of();} } // if(X==null){if(f==1)return;X=O.of();}
 static O x7; static void z7(O p, O q, java.util.List<O> l) { if(x7==null){if(f==1){in();return;}x7=O.of();} } // if(X==null){if(f==1){in();return;}X=O.of();}
 static O x8; static void z8(O p, O q, java.util.List<O> l) { if(x8==null){if(in3()==1){return;}x8=O.of();} } // if(X==null){if(in3()==1){return;}X=O.of();}
 static O x9; static void z9(O p, O q, java.util.List<O> l) { if(x9==null){if(in3()==1){throw new Error();}x9=O.of();} } // if(X==null){if(in3()==1){throw new Error();}X=O.of();}
 static O x10; static void z10(O p, O q, java.util.List<O> l) { if(x10==null){if(in3()==1){throw new Error();}x10=p;} } // if(X==null){if(in3()==1){throw new Error();}X=p;}
 static O x11; static void z11(O p, O q, java.util.List<O> l) { if(x11==null){if(f==1){throw new Error();}x11=O.of();} } // if(X==null){if(f==1){throw new Error();}X=O.of();}
 static O x12; static void z12(O p, O q, java.util.List<O> l) { if(x12==null){try{x12=in();}catch(Error h){return;}} } // if(X==null){try{X=in();}catch(Error h){return;}}
 static O x13; static void z13(O p, O q, java.util.List<O> l) { if(x13==null){try{in();}catch(Error h){return;}x13=p;} } // if(X==null){try{in();}catch(Error h){return;}X=p;}
 static O x14; static void z14(O p, O q, java.util.List<O> l) { if(x14==null){try{in();}catch(Error h){return;}x14=O.of();} } // if(X==null){try{in();}catch(Error h){return;}X=O.of();}
 static O x15; static void z15(O p, O q, java.util.List<O> l) { if(x15==null){try{f=2;}catch(Error h){in();return;}x15=O.of();} } // if(X==null){try{f=2;}catch(Error h){in();return;}X=O.of();}
 static O x17; static void z17(O p, O q, java.util.List<O> l) { if(x17==null){try{in();return;}finally{x17=O.of();}} } // if(X==null){try{in();return;}finally{X=O.of();}}
 static O x18; static void z18(O p, O q, java.util.List<O> l) { if(x18==null){in();for(O w:l){if(f==2){x18=O.of();return;}}x18=O.of();} } // if(X==null){in();for(O w:l){if(f==2){X=O.of();return;}}X=O.of();}
 static O x19; static void z19(O p, O q, java.util.List<O> l) { if(x19!=null){in();return;}x19=O.of(); } // if(X!=null){in();return;}X=O.of();
 static O x20; static void z20(O p, O q, java.util.List<O> l) { if(x20!=null){if(x20.num()==2){return;}x20=O.of();} } // if(X!=null){if(X.num()==2){return;}X=O.of();}
 static O x21; static void z21(O p, O q, java.util.List<O> l) { if(x21!=null){if(x21.num()==2){return;}}x21=O.of(); } // if(X!=null){if(X.num()==2){return;}}X=O.of();
 static O x22; static void z22(O p, O q, java.util.List<O> l) { if(x22==null||x22.num()==3){x22=O.of();} } // if(X==null||X.num()==3){X=O.of();}
 static O x23; static void z23(O p, O q, java.util.List<O> l) { if(x23!=null&&x23.num()==3){return;}x23=O.of(); } // if(X!=null&&X.num()==3){return;}X=O.of();
 static O x24; static void z24(O p, O q, java.util.List<O> l) { if(x24!=null&&x24.num()==3)return;x24=p; } // if(X!=null&&X.num()==3)return;X=p;
 static O in() { return null; } static int in3() { return f; } }
