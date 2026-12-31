package merged;
import java.util.*;
class V { int f; final Object mine = new Object(); private final Object pm = new Object(); static Object L = new Object(); Object[] arr = {pm}; O in() { return new O(); } int in3() { return f; } V(int v) { f = v; }
 static O x1; static O y1; void m1(O p, Object q) throws Exception { if(x1==null){y1=new O();x1=new O();} } // if(X==null){Y=new O();X=new O();}
 static O x2; static O y2; void m2(O p, Object q) throws Exception { if(x2==null){y2=p;x2=new O();} } // if(X==null){Y=p;X=new O();}
 static O x3; static O y3; void m3(O p, Object q) throws Exception { if(x3==null){y3=new O();x3=p;} } // if(X==null){Y=new O();X=p;}
 static O x4; static O y4; void m4(O p, Object q) throws Exception { if(x4==null){y4=null;x4=p;} } // if(X==null){Y=null;X=p;}
 static int i5; static O x5; void m5(O p, Object q) throws Exception { if(x5==null){i5=3;x5=p;} } // if(X==null){I=3;X=p;}
 static int i6; static O x6; void m6(O p, Object q) throws Exception { if(x6==null){i6=3;x6=new O();} } // if(X==null){I=3;X=new O();}
 static O x7; static O y7; void m7(O p, Object q) throws Exception { if(x7==null&&y7==null){y7=p;x7=p;} } // if(X==null&&Y==null){Y=p;X=p;}
 static int i8; static O x8; static O y8; void m8(O p, Object q) throws Exception { if(x8==null&&i8==3){y8=p;x8=p;} } // if(X==null&&I==3){Y=p;X=p;}
 static O x9; static O y9; void m9(O p, Object q) throws Exception { if(x9==null){Object z=y9;x9=p;} } // if(X==null){Object z=Y;X=p;}
 static O x10; void m10(O p, Object q) throws Exception { if(x10==null){f=3;x10=p;} } // if(X==null){f=3;X=p;}
 static O x11; static O y11; void m11(O p, Object q) throws Exception { if(x11!=null){y11=p;x11=p;} } // if(X!=null){Y=p;X=p;}
 static O x12; static O y12; void m12(O p, Object q) throws Exception { if(x12!=null){y12=p;x12=null;} } // if(X!=null){Y=p;X=null;}
 static int i13; static O x13; void m13(O p, Object q) throws Exception { if(x13!=null){i13=3;x13=null;} } // if(X!=null){I=3;X=null;}
 static O x14; void m14(O p, Object q) throws Exception { if(x14==null)x14=X2.K; } // if(X==null)X=X2.K
 static O x15; static O y15; void m15(O p, Object q) throws Exception { if(x15==null){x15=p;y15=p;} } // if(X==null){X=p;Y=p;}
 static O x16; void m16(O p, Object q) throws Exception { x16.touch();x16=null; } // X.touch();X=null
 static O x17; void m17(O p, Object q) throws Exception { x17.touch();x17=p; } // X.touch();X=p
 static O x18; void m18(O p, Object q) throws Exception { x18.k=3;x18=p; } // X.k=3;X=p
 static O x19; void m19(O p, Object q) throws Exception { x19.k=3;x19=null; } // X.k=3;X=null
 static O x20; void m20(O p, Object q) throws Exception { f=x20.k;x20=null; } // f=X.k;X=null
 static O x23; void m23(O p, Object q) throws Exception { if(x23.k==0){x23=p;} } // if(X.k==0){X=p;}
 static O x24; void m24(O p, Object q) throws Exception { p.touch();x24=p; } // p.touch();X=p
 static O x25; void m25(O p, Object q) throws Exception { Object k=x25.touch();x25=null; } // Object k=X.touch();X=null
 static O[] a26; void m26(O p, Object q) throws Exception { a26[0]=p;a26=null; } // A[0]=p;A=null
 static O[] a27; void m27(O p, Object q) throws Exception { a27[0]=null;a27=new O[1]; } // A[0]=null;A=new O[1]
 static O[] a28; void m28(O p, Object q) throws Exception { int k=a28.length;a28=null; } // int k=A.length;A=null
 static O x29; void m29(O p, Object q) throws Exception { synchronized(x29){x29=null;} } // synchronized(X){X=null;}
 static O x30; void m30(O p, Object q) throws Exception { synchronized(mine){x30=new O();} } // synchronized(mine){X=new O();}
 static O x31; void m31(O p, Object q) throws Exception { synchronized(mine){x31=null;} } // synchronized(mine){X=null;}
 static O x32; void m32(O p, Object q) throws Exception { synchronized(mine){if(f>3)x32=null;} } // synchronized(mine){if(f>3)X=null;}
 static O x33; void m33(O p, Object q) throws Exception { synchronized(pm){x33=new O();} } // synchronized(pm){X=new O();}
 static O x34; void m34(O p, Object q) throws Exception { synchronized(pm){O k=x34;x34=null;} } // synchronized(pm){O k=X;X=null;}
 static O x35; void m35(O p, Object q) throws Exception { synchronized(this){try{x35=p;}finally{in();}} } // synchronized(this){try{X=p;}finally{in();}}
 void m36(O p, Object q) throws Exception { synchronized(this){return;} } // synchronized(this){return;}
 static O x37; void m37(O p, Object q) throws Exception { synchronized(this.mine){x37=p;} } // synchronized(this.mine){X=p;}
 static O x38; void m38(O p, Object q) throws Exception { synchronized(p){synchronized(q){x38=p;}} } // synchronized(p){synchronized(q){X=p;}}
 static O x39; void m39(O p, Object q) throws Exception { synchronized(this){synchronized(V.class){x39=p;}} } // synchronized(this){synchronized(V.class){X=p;}}
 static O x40; void m40(O p, Object q) throws Exception { synchronized(V.class){synchronized(this){x40=p;}} } // synchronized(V.class){synchronized(this){X=p;}}
 static O x41; void m41(O p, Object q) throws Exception { synchronized(this){synchronized(L){}x41=p;} } // synchronized(this){synchronized(L){}X=p;}
 static O x42; void m42(O p, Object q) throws Exception { synchronized(L){synchronized(this){}x42=p;} } // synchronized(L){synchronized(this){}X=p;}
 static O[] a43; void m43(O p, Object q) throws Exception { synchronized(this){a43[0]=p;} } // synchronized(this){A[0]=p;}
 static O x44; void m44(O p, Object q) throws Exception { synchronized(this){x44.k=3;} } // synchronized(this){X.k=3;}
 static volatile O vv45; void m45(O p, Object q) throws Exception { synchronized(this){vv45=p;} } // synchronized(this){VV=p;}
 void m46(O p, Object q) throws Exception { synchronized(this){O.K2=3;} } // synchronized(this){O.K2=3;}
 static int i47; void m47(O p, Object q) throws Exception { synchronized(this){i47++;}synchronized(L){i47++;} } // synchronized(this){I++;}synchronized(L){I++;}
 static int i48; void m48(O p, Object q) throws Exception { synchronized(L){i48++;}synchronized(this){i48++;} } // synchronized(L){I++;}synchronized(this){I++;}
 static int i49; void m49(O p, Object q) throws Exception { synchronized(L=new Object()){i49++;} } // synchronized(L=new Object()){I++;}
 static int i50; void m50(O p, Object q) throws Exception { synchronized(this){while(f>3)i50++;} } // synchronized(this){while(f>3)I++;}
 static int i51; void m51(O p, Object q) throws Exception { synchronized(this){i51=Math.max(i51,3);} } // synchronized(this){I=Math.max(I,3);}
 static int i52; void m52(O p, Object q) throws Exception { synchronized(getClass().getName()){i52=2;} } // synchronized(getClass().getName()){I=2;}
 static int i53; void m53(O p, Object q) throws Exception { Class<?> k=getClass();synchronized(k){i53=2;} } // Class<?> k=getClass();synchronized(k){I=2;}
 static int i54; void m54(O p, Object q) throws Exception { Class<?> k=V.class;synchronized(k){i54=2;} } // Class<?> k=V.class;synchronized(k){I=2;}
 static int i55; void m55(O p, Object q) throws Exception { synchronized("a"){i55=2;} } // synchronized("a"){I=2;}
 static int i56; void m56(O p, Object q) throws Exception { synchronized(new Object()){i56=2;} } // synchronized(new Object()){I=2;}
 static int i57; void m57(O p, Object q) throws Exception { synchronized(arr[0]){i57=2;} } // synchronized(arr[0]){I=2;}
 static int i58; void m58(O p, Object q) throws Exception { synchronized(p.o){i58=2;} } // synchronized(p.o){I=2;}
 static O x59; void m59(O p, Object q) throws Exception { if(x59==null)x59=in();else in(); } // if(X==null)X=in();else in()
 static O x60; void m60(O p, Object q) throws Exception { if(!(x60!=null))x60=in(); } // if(!(X!=null))X=in()
 static O x61; void m61(O p, Object q) throws Exception { if(!(x61==null))return;x61=in(); } // if(!(X==null))return;X=in()
 static O x62; void m62(O p, Object q) throws Exception { if((x62==null))x62=in(); } // if((X==null))X=in()
 static O x63; void m63(O p, Object q) throws Exception { if(f>3||x63==null)x63=in(); } // if(f>3||X==null)X=in()
 static O x64; void m64(O p, Object q) throws Exception { if(f>3||x64!=null)x64=in(); } // if(f>3||X!=null)X=in()
 static O x65; void m65(O p, Object q) throws Exception { if(x65==null&&f>3||f<2)x65=in(); } // if(X==null&&f>3||f<2)X=in()
 static O x66; void m66(O p, Object q) throws Exception { if(x66!=null){return;}else{x66=in();} } // if(X!=null){return;}else{X=in();}
 static O x67; void m67(O p, Object q) throws Exception { if(x67==null){if(f>3){x67=in();}} } // if(X==null){if(f>3){X=in();}}
 static O x68; void m68(O p, Object q) throws Exception { if(x68==null){if(f>3){return;}x68=in();} } // if(X==null){if(f>3){return;}X=in();}
 static O x69; void m69(O p, Object q) throws Exception { boolean b=x69==null;if(b)x69=in(); } // boolean b=X==null;if(b)X=in()
 static O x70; void m70(O p, Object q) throws Exception { boolean b=x70==null;x70=in(); } // boolean b=X==null;X=in()
 static O x71; void m71(O p, Object q) throws Exception { O k=x71==null?p:p;x71=in(); } // O k=X==null?p:p;X=in()
 static O x72; void m72(O p, Object q) throws Exception { O k=x72==null?(x72=in()):x72; } // O k=X==null?(X=in()):X
 static O x73; void m73(O p, Object q) throws Exception { O k=x73!=null?x73:(x73=in()); } // O k=X!=null?X:(X=in())
 static O x74; void m74(O p, Object q) throws Exception { O k=x74!=null?x74:in();x74=k; } // O k=X!=null?X:in();X=k
 static O x75; void m75(O p, Object q) throws Exception { while(x75==null){x75=in();} } // while(X==null){X=in();}
 static O x76; void m76(O p, Object q) throws Exception { do{x76=in();}while(x76==null); } // do{X=in();}while(X==null)
 static O x77; void m77(O p, Object q) throws Exception { for(;x77==null;)x77=in(); } // for(;X==null;)X=in()
 static O x79; static O y79; void m79(O p, Object q) throws Exception { if(x79==null){y79=in();}x79=in(); } // if(X==null){Y=in();}X=in()
 static O x80; void m80(O p, Object q) throws Exception { if(x80==null)throw new Error();x80=in(); } // if(X==null)throw new Error();X=in()
 static StringBuilder sb81; void m81(O p, Object q) throws Exception { sb81=new StringBuilder();sb81.append("x"); } // SB=new StringBuilder();SB.append("x")
 static StringBuilder sb82; void m82(O p, Object q) throws Exception { if(sb82==null){sb82=new StringBuilder();sb82.append("x");} } // if(SB==null){SB=new StringBuilder();SB.append("x");}
 static Map<O,O> m83; void m83(O p, Object q) throws Exception { if(m83==null){m83=new HashMap<>();m83.put(p,p);} } // if(M==null){M=new HashMap<>();M.put(p,p);}
 static Map<O,O> m84; void m84(O p, Object q) throws Exception { if(m84==null){m84=new HashMap<>();m84=null;} } // if(M==null){M=new HashMap<>();M=null;}
 static Properties pr85; void m85(O p, Object q) throws Exception { if(pr85==null){pr85=new Properties();pr85.setProperty("a","b");} } // if(PR==null){PR=new Properties();PR.setProperty("a","b");}
 static Date dt86; void m86(O p, Object q) throws Exception { if(dt86==null){dt86=new Date();dt86.setTime(3);} } // if(DT==null){DT=new Date();DT.setTime(3);}
 static java.util.concurrent.ConcurrentHashMap<O,O> cm87; void m87(O p, Object q) throws Exception { if(cm87==null){cm87=new java.util.concurrent.ConcurrentHashMap<>();cm87.put(p,p);} } // if(CM==null){CM=new java.util.concurrent.ConcurrentHashMap<>();CM.put(p,p);}
 static Object ob88; void m88(O p, Object q) throws Exception { if(ob88==null){ob88=new ArrayList<O>();ob88.hashCode();} } // if(OB==null){OB=new ArrayList<O>();OB.hashCode();}
 static Collection<O> co89; void m89(O p, Object q) throws Exception { if(co89==null){co89=new ArrayList<>();co89.add(p);} } // if(CO==null){CO=new ArrayList<>();CO.add(p);}
 static int[] ii90; void m90(O p, Object q) throws Exception { if(ii90==null){ii90=new int[3];ii90[0]=1;} } // if(II==null){II=new int[3];II[0]=1;}
 static Thread th91; void m91(O p, Object q) throws Exception { if(th91==null){th91=new Thread();th91.start();} } // if(TH==null){TH=new Thread();TH.start();}
 static java.awt.Font fo92; void m92(O p, Object q) throws Exception { if(fo92==null){fo92=new java.awt.Font("a",1,1);} } // if(FO==null){FO=new java.awt.Font("a",1,1);}
 static javax.swing.JPanel pa93; void m93(O p, Object q) throws Exception { if(pa93==null){pa93=new javax.swing.JPanel();} } // if(PA==null){PA=new javax.swing.JPanel();}
 static java.util.logging.Logger lg94; void m94(O p, Object q) throws Exception { if(lg94==null){lg94=java.util.logging.Logger.getLogger("a");} } // if(LG==null){LG=java.util.logging.Logger.getLogger("a");}
 static Integer in95; void m95(O p, Object q) throws Exception { if(in95==null){in95=in3();} } // if(IN==null){IN=in3();}
 static Class<?> cl96; void m96(O p, Object q) throws Exception { if(cl96==null){cl96=in().getClass();} } // if(CL==null){CL=in().getClass();}
 static String st97; void m97(O p, Object q) throws Exception { if(st97==null){st97=in().toString();} } // if(ST==null){ST=in().toString();}
 static Integer it98; void m98(O p, Object q) throws Exception { if(it98==null){it98=Integer.valueOf(4);} } // if(IT==null){IT=Integer.valueOf(4);}
 static Boolean bo99; void m99(O p, Object q) throws Exception { if(bo99==null){bo99=Boolean.TRUE;} } // if(BO==null){BO=Boolean.TRUE;}
 static Boolean bo100; void m100(O p, Object q) throws Exception { if(bo100==null){bo100=Boolean.valueOf(in3()>2);} } // if(BO==null){BO=Boolean.valueOf(in3()>2);}
 static Thread.State en101; void m101(O p, Object q) throws Exception { if(en101==null){en101=Thread.currentThread().getState();} } // if(EN==null){EN=Thread.currentThread().getState();}
 static java.net.URI ur102; void m102(O p, Object q) throws Exception { if(ur102==null){ur102=new java.net.URI("x");} } // if(UR==null){UR=new java.net.URI("x");}
}
class O { static final int K = 3; static int K2 = 4; int k; Object o; O() { } O(int k) { this.k = k; } static O of() { return null; } static void of2() { } O touch() { k++; return this; } O self() { return this; } static void eat(O o) { } } class X2 { static O K; }
