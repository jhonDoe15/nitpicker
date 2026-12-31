package joined;
class V { int f;
 static O x0; static O y0; void m0(O p, Object q, Thread.State st) { if(x0.other()==null){x0=p;} } // if(X.other()==null){X=p;}
 static O x1; static O y1; void m1(O p, Object q, Thread.State st) { if(x1.o2==null){x1=p;} } // if(X.o2==null){X=p;}
 static O x2; static O y2; void m2(O p, Object q, Thread.State st) { if(x2.o2==null){x2=null;} } // if(X.o2==null){X=null;}
 static O x3; static O y3; void m3(O p, Object q, Thread.State st) { if(x3.other()==null){x3=null;} } // if(X.other()==null){X=null;}
 static O x4; static O y4; void m4(O p, Object q, Thread.State st) { if(x4.other()!=null){x4=null;} } // if(X.other()!=null){X=null;}
 static O x6; static O y6; void m6(O p, Object q, Thread.State st) { if(x6.str()==null){x6=p;} } // if(X.str()==null){X=p;}
 static O x8; static O y8; void m8(O p, Object q, Thread.State st) { if(x8.arg(p)==null){x8=p;} } // if(X.arg(p)==null){X=p;}
 static O x9; static O y9; void m9(O p, Object q, Thread.State st) { if(q.toString()==null){x9=p;} } // if(q.toString()==null){X=p;}
 static O x12; static O y12; void m12(O p, Object q, Thread.State st) { if(x12!=null){if(y12==null){x12=p;}} } // if(X!=null){if(Y==null){X=p;}}
 static O x14; static O y14; void m14(O p, Object q, Thread.State st) { if(x14!=null){if(in()==null){x14=p;}} } // if(X!=null){if(in()==null){X=p;}}
 static O x15; static O y15; void m15(O p, Object q, Thread.State st) { if(x15!=null){if(x15.self()==null){f=2;}x15=p;} } // if(X!=null){if(X.self()==null){f=2;}X=p;}
 static O x16; static O y16; void m16(O p, Object q, Thread.State st) { if(x16!=null){O k=x16.self();if(k==null){k=p;}x16=p;} } // if(X!=null){O k=X.self();if(k==null){k=p;}X=p;}
 static O x17; static O y17; void m17(O p, Object q, Thread.State st) { if(x17!=null){O k=x17.self();while(k==null){k=p;}x17=p;} } // if(X!=null){O k=X.self();while(k==null){k=p;}X=p;}
 static O x23; static O y23; void m23(O p, Object q, Thread.State st) { if(x23.self()==null){return;}x23=p; } // if(X.self()==null){return;}X=p;
 static O x24; static O y24; void m24(O p, Object q, Thread.State st) { if(x24.o2.o2==null){x24=p;} } // if(X.o2.o2==null){X=p;}
 static O x25; static O y25; void m25(O p, Object q, Thread.State st) { O k=x25.o2;if(k==null){x25=p;} } // O k=X.o2;if(k==null){X=p;}
 static O x26; static O y26; void m26(O p, Object q, Thread.State st) { O k=x26.o2;k.k=3;x26=p; } // O k=X.o2;k.k=3;X=p;
 static O x27; static O y27; void m27(O p, Object q, Thread.State st) { if(x27==null){x27=sin();} } // if(X==null){X=sin();}
 static O x28; static O y28; void m28(O p, Object q, Thread.State st) { if(x28==null){x28=sin();}if(x28==null){x28=sin();} } // if(X==null){X=sin();}if(X==null){X=sin();}
 static O x29; static O y29; void m29(O p, Object q, Thread.State st) { if(x29==null){x29=in();}if(x29==null){x29=in();} } // if(X==null){X=in();}if(X==null){X=in();}
 static O x30; static O y30; void m30(O p, Object q, Thread.State st) { if(x30==null){x30=in();x30.touch();} } // if(X==null){X=in();X.touch();}
 static O x31; static O y31; void m31(O p, Object q, Thread.State st) { if(x31==null){sin();x31=p;} } // if(X==null){sin();X=p;}
 static O x32; static O y32; void m32(O p, Object q, Thread.State st) { if(x32!=null){sin();x32=p;} } // if(X!=null){sin();X=p;}
 static O x33; static O y33; void m33(O p, Object q, Thread.State st) { if(x33!=null){sin();x33=null;} } // if(X!=null){sin();X=null;}
 static O x34; static O y34; void m34(O p, Object q, Thread.State st) { if(x34!=null){synchronized(this){x34=null;}} } // if(X!=null){synchronized(this){X=null;}}
 static O x35; static O y35; void m35(O p, Object q, Thread.State st) { if(x35!=null){f=Math.max(f,3);x35=p;} } // if(X!=null){f=Math.max(f,3);X=p;}
 static O x36; static O y36; void m36(O p, Object q, Thread.State st) { if(x36!=null){String s="a"+f;x36=p;} } // if(X!=null){String s="a"+f;X=p;}
 static O x37; static O y37; void m37(O p, Object q, Thread.State st) { if(x37!=null){Runnable r=()->{};x37=p;} } // if(X!=null){Runnable r=()->{};X=p;}
 static O x38; static O y38; void m38(O p, Object q, Thread.State st) { if(x38==null){Object o=f;x38=p;} } // if(X==null){Object o=f;X=p;}
 static O x39; static O y39; void m39(O p, Object q, Thread.State st) { if(x39!=null){for(String s:st.name().split("a")){f++;}x39=null;} } // if(X!=null){for(String s:st.name().split("a")){f++;}X=null;}
 static O x40; static O y40; void m40(O p, Object q, Thread.State st) { if(x40!=null){assert f>3;x40=null;} } // if(X!=null){assert f>3;X=null;}
 static O x41; static O y41; void m41(O p, Object q, Thread.State st) { if(x41==null){assert f>3;x41=p;} } // if(X==null){assert f>3;X=p;}
 static O x42; static O y42; void m42(O p, Object q, Thread.State st) { x42=new O();x42.k=2;x42=null; } // X=new O();X.k=2;X=null;
 static O x43; static O y43; void m43(O p, Object q, Thread.State st) { x43=new O();if(f==2){x43=null;} } // X=new O();if(f==2){X=null;}
 static O x44; static O y44; void m44(O p, Object q, Thread.State st) { O k=new O();x44=k;x44=null; } // O k=new O();X=k;X=null;
 static O x45; static O y45; void m45(O p, Object q, Thread.State st) { O k=new O();x45=k;k.k=3;x45=null; } // O k=new O();X=k;k.k=3;X=null;
 static O x46; static O y46; void m46(O p, Object q, Thread.State st) { O k=null;x46=k;x46=p; } // O k=null;X=k;X=p;
 static O x47; static O y47; void m47(O p, Object q, Thread.State st) { O k=null;if(x47!=null){k=x47;}x47=k; } // O k=null;if(X!=null){k=X;}X=k;
 static O x48; static O y48; void m48(O p, Object q, Thread.State st) { if(x48!=null){O k=x48;x48=null;k.touch();} } // if(X!=null){O k=X;X=null;k.touch();}
 static O x49; static O y49; void m49(O p, Object q, Thread.State st) { O k=x49;x49=null;if(k!=null){k.touch();} } // O k=X;X=null;if(k!=null){k.touch();}
 static O x50; static O y50; void m50(O p, Object q, Thread.State st) { O k=x50;if(k!=null){k.touch();x50=null;} } // O k=X;if(k!=null){k.touch();X=null;}
 static O x51; static O y51; void m51(O p, Object q, Thread.State st) { O k=x51;if(k!=null){x51=null;} } // O k=X;if(k!=null){X=null;}
 static O x52; static O y52; void m52(O p, Object q, Thread.State st) { O k=x52;if(k!=null){y52=k;x52=p;} } // O k=X;if(k!=null){Y=k;X=p;}
 static O x53; static O y53; void m53(O p, Object q, Thread.State st) { O k=x53;y53=k;x53=p; } // O k=X;Y=k;X=p;
 static O x54; static O y54; void m54(O p, Object q, Thread.State st) { O k=x54;if(k==null){x54=p;}else{x54=k;} } // O k=X;if(k==null){X=p;}else{X=k;}
 static O x55; static O y55; void m55(O p, Object q, Thread.State st) { if((x55)==(null)){x55=p;} } // if((X)==(null)){X=p;}
 static O x56; static O y56; void m56(O p, Object q, Thread.State st) { if(null==x56){x56=p;} } // if(null==X){X=p;}
 static O x57; static O y57; void m57(O p, Object q, Thread.State st) { if(null!=x57){x57=null;} } // if(null!=X){X=null;}
 static O x58; static O y58; void m58(O p, Object q, Thread.State st) { if(!(x58==null)){x58=null;} } // if(!(X==null)){X=null;}
 static O x59; static O y59; void m59(O p, Object q, Thread.State st) { boolean b=x59==null;if(b){x59=p;} } // boolean b=X==null;if(b){X=p;}
 static O x60; static O y60; void m60(O p, Object q, Thread.State st) { if(f==1&&x60==null){x60=p;} } // if(f==1&&X==null){X=p;}
 static O x61; static O y61; void m61(O p, Object q, Thread.State st) { if(f==1||x61==null){x61=p;} } // if(f==1||X==null){X=p;}
 static O x62; static O y62; void m62(O p, Object q, Thread.State st) { if(x62==null)x62=p;else x62=null; } // if(X==null)X=p;else X=null;
 static O x63; static O y63; void m63(O p, Object q, Thread.State st) { if(x63==null)x63=p;else x63.k=3; } // if(X==null)X=p;else X.k=3;
 static O x64; static O y64; void m64(O p, Object q, Thread.State st) { if(x64==null){try{x64=in();}catch(RuntimeException e){x64=p;}} } // if(X==null){try{X=in();}catch(RuntimeException e){X=p;}}
 static O x65; static O y65; void m65(O p, Object q, Thread.State st) { if(x65!=null){try{x65.touch();x65=null;}catch(RuntimeException e){x65=null;}} } // if(X!=null){try{X.touch();X=null;}catch(RuntimeException e){X=null;}}
 static O x67; static O y67; void m67(O p, Object q, Thread.State st) { if(x67!=null){f=f==1?2:3;x67=null;} } // if(X!=null){f=f==1?2:3;X=null;}
 static O x68; static O y68; void m68(O p, Object q, Thread.State st) { if(x68!=null){switch(f){case 1:f=2;}x68=null;} } // if(X!=null){switch(f){case 1:f=2;}X=null;}
 static O x69; static O y69; void m69(O p, Object q, Thread.State st) { if(x69!=null){while(f>2)f--;x69=null;} } // if(X!=null){while(f>2)f--;X=null;}
 static O x70; static O y70; void m70(O p, Object q, Thread.State st) { if(x70!=null){while(f>2){f--;x70=null;}} } // if(X!=null){while(f>2){f--;X=null;}}
 static O x71; static O y71; void m71(O p, Object q, Thread.State st) { if(x71==null){while(f>2){f--;x71=p;}} } // if(X==null){while(f>2){f--;X=p;}}
 static O x72; static O y72; void m72(O p, Object q, Thread.State st) { if(x72!=null){do{f--;}while(f>2);x72=null;} } // if(X!=null){do{f--;}while(f>2);X=null;}
 O in() { return null; } static O sin() { return null; } int in3() { return 3; } }
class O { int k; O o2; O touch() { k++; return this; } O self() { return this; } O other() { return o2; } O arg(O a) { return a; } String str() { return "a" + k; } boolean bool() { return k == 1; } int num() { return k; } }
