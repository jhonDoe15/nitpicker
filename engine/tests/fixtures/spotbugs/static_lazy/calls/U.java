package calls;
class U { static int f; static synchronized void sy() { }
 static O x0; static void m0(O p, O q, O[] st, java.util.List<O> l) { if(x0!=null){return;}{in();if(f==1){x0=p;}} } // in();if(f==1){X=p;}
 static O x1; static void m1(O p, O q, O[] st, java.util.List<O> l) { if(x1!=null){return;}{O y=in();if(y!=null){x1=y;}} } // O y=in();if(y!=null){X=y;}
 static O x2; static void m2(O p, O q, O[] st, java.util.List<O> l) { if(x2!=null){return;}{O y=in();if(y!=null)x2=y;} } // O y=in();if(y!=null)X=y;
 static O x3; static void m3(O p, O q, O[] st, java.util.List<O> l) { if(x3!=null){return;}{O y=in();if(y!=null){f=2;x3=y;}} } // O y=in();if(y!=null){f=2;X=y;}
 static O x4; static void m4(O p, O q, O[] st, java.util.List<O> l) { if(x4!=null){return;}{O y=in();if(y!=null){y.k=3;x4=y;}} } // O y=in();if(y!=null){y.k=3;X=y;}
 static O x5; static void m5(O p, O q, O[] st, java.util.List<O> l) { if(x5!=null){return;}{O y=in();if(y!=null){y.touch();x5=y;}} } // O y=in();if(y!=null){y.touch();X=y;}
 static O x6; static void m6(O p, O q, O[] st, java.util.List<O> l) { if(x6!=null){return;}{O y=in();if(y==null){y=p;}x6=y;} } // O y=in();if(y==null){y=p;}X=y;
 static O x7; static void m7(O p, O q, O[] st, java.util.List<O> l) { if(x7!=null){return;}{O y=in();if(y==null){return;}x7=y;} } // O y=in();if(y==null){return;}X=y;
 static O x8; static void m8(O p, O q, O[] st, java.util.List<O> l) { if(x8!=null){return;}{O y=in();if(y==null){throw new Error();}x8=y;} } // O y=in();if(y==null){throw new Error();}X=y;
 static O x9; static void m9(O p, O q, O[] st, java.util.List<O> l) { if(x9!=null){return;}{O y=in();if(y==null){x9=p;}else{x9=y;}} } // O y=in();if(y==null){X=p;}else{X=y;}
 static O x10; static void m10(O p, O q, O[] st, java.util.List<O> l) { if(x10!=null){return;}{O y=in();x10=y!=null?y:p;} } // O y=in();X=y!=null?y:p;
 static O x11; static void m11(O p, O q, O[] st, java.util.List<O> l) { if(x11!=null){return;}{if(in3()>2){x11=p;}} } // if(in3()>2){X=p;}
 static O x12; static void m12(O p, O q, O[] st, java.util.List<O> l) { if(x12!=null){return;}{if(in3()>2){f=1;x12=p;}} } // if(in3()>2){f=1;X=p;}
 static O x13; static void m13(O p, O q, O[] st, java.util.List<O> l) { if(x13!=null){return;}{if(in3()>2){f=1;}else{x13=p;}} } // if(in3()>2){f=1;}else{X=p;}
 static O x14; static void m14(O p, O q, O[] st, java.util.List<O> l) { if(x14!=null){return;}{if(in3()>2){x14=new O();}} } // if(in3()>2){X=new O();}
 static O x15; static void m15(O p, O q, O[] st, java.util.List<O> l) { if(x15!=null){return;}{if(f==3){x15=new O();}} } // if(f==3){X=new O();}
 static O x16; static void m16(O p, O q, O[] st, java.util.List<O> l) { if(x16!=null){return;}{if(f==3){in();}x16=p;} } // if(f==3){in();}X=p;
 static O x17; static void m17(O p, O q, O[] st, java.util.List<O> l) { if(x17!=null){return;}{if(f==3){in();return;}x17=p;} } // if(f==3){in();return;}X=p;
 static O x18; static void m18(O p, O q, O[] st, java.util.List<O> l) { if(x18!=null){return;}{if(f==3){in();}else{f=2;}x18=p;} } // if(f==3){in();}else{f=2;}X=p;
 static O x19; static void m19(O p, O q, O[] st, java.util.List<O> l) { if(x19!=null){return;}{if(f==3){in();}else{in();}x19=p;} } // if(f==3){in();}else{in();}X=p;
 static O x20; static void m20(O p, O q, O[] st, java.util.List<O> l) { if(x20!=null){return;}{if(f==3){f=2;}else{in();}x20=p;} } // if(f==3){f=2;}else{in();}X=p;
 static O x21; static void m21(O p, O q, O[] st, java.util.List<O> l) { if(x21!=null){return;}{if(f==3){throw new Error();}x21=p;} } // if(f==3){throw new Error();}X=p;
 static O x22; static void m22(O p, O q, O[] st, java.util.List<O> l) { if(x22!=null){return;}{if(f==3){O.of();}x22=p;} } // if(f==3){O.of();}X=p;
 static O x23; static void m23(O p, O q, O[] st, java.util.List<O> l) { if(x23!=null){return;}{assert f>3;x23=p;} } // assert f>3;X=p;
 static O x24; static void m24(O p, O q, O[] st, java.util.List<O> l) { if(x24!=null){return;}{assert f>3:"a";x24=p;} } // assert f>3:"a";X=p;
 static O x25; static void m25(O p, O q, O[] st, java.util.List<O> l) { if(x25!=null){return;}{for(int j=0;j<3;j++){in();}x25=p;} } // for(int j=0;j<3;j++){in();}X=p;
 static O x26; static void m26(O p, O q, O[] st, java.util.List<O> l) { if(x26!=null){return;}{for(int j=0;j<in3();j++){}x26=p;} } // for(int j=0;j<in3();j++){}X=p;
 static O x27; static void m27(O p, O q, O[] st, java.util.List<O> l) { if(x27!=null){return;}{for(int j=0;j<in3();j++){x27=p;}} } // for(int j=0;j<in3();j++){X=p;}
 static O x28; static void m28(O p, O q, O[] st, java.util.List<O> l) { if(x28!=null){return;}{for(int j=0;j<3;j++){in();x28=p;}} } // for(int j=0;j<3;j++){in();X=p;}
 static O x29; static void m29(O p, O q, O[] st, java.util.List<O> l) { if(x29!=null){return;}{while(in3()>2){f=2;}x29=p;} } // while(in3()>2){f=2;}X=p;
 static O x30; static void m30(O p, O q, O[] st, java.util.List<O> l) { if(x30!=null){return;}{while(in3()>2){x30=p;}} } // while(in3()>2){X=p;}
 static O x31; static void m31(O p, O q, O[] st, java.util.List<O> l) { if(x31!=null){return;}{in();while(f>2){f=2;}x31=p;} } // in();while(f>2){f=2;}X=p;
 static O x32; static void m32(O p, O q, O[] st, java.util.List<O> l) { if(x32!=null){return;}{in();while(f>2){f=2;x32=p;}} } // in();while(f>2){f=2;X=p;}
 static O x33; static void m33(O p, O q, O[] st, java.util.List<O> l) { if(x33!=null){return;}{in();for(int j=0;j<3;j++){x33=p;}} } // in();for(int j=0;j<3;j++){X=p;}
 static O x34; static void m34(O p, O q, O[] st, java.util.List<O> l) { if(x34!=null){return;}{in();if(f==1){f=2;}x34=p;} } // in();if(f==1){f=2;}X=p;
 static O x35; static void m35(O p, O q, O[] st, java.util.List<O> l) { if(x35!=null){return;}{in();if(f==1){f=2;}else{f=3;}x35=p;} } // in();if(f==1){f=2;}else{f=3;}X=p;
 static O x36; static void m36(O p, O q, O[] st, java.util.List<O> l) { if(x36!=null){return;}{in();if(f==1){x36=p;}else{x36=p;}} } // in();if(f==1){X=p;}else{X=p;}
 static O x37; static void m37(O p, O q, O[] st, java.util.List<O> l) { if(x37!=null){return;}{in();if(f==1){f=2;}else{x37=p;}} } // in();if(f==1){f=2;}else{X=p;}
 static O x38; static void m38(O p, O q, O[] st, java.util.List<O> l) { if(x38!=null){return;}{in();if(f==1){f=2;if(f==3){f=4;}x38=p;}} } // in();if(f==1){f=2;if(f==3){f=4;}X=p;}
 static O x39; static void m39(O p, O q, O[] st, java.util.List<O> l) { if(x39!=null){return;}{in();if(f==1&&f==2){x39=p;}} } // in();if(f==1&&f==2){X=p;}
 static O x40; static void m40(O p, O q, O[] st, java.util.List<O> l) { if(x40!=null){return;}{if(in3()==1&&f==2){x40=p;}} } // if(in3()==1&&f==2){X=p;}
 static O x41; static void m41(O p, O q, O[] st, java.util.List<O> l) { if(x41!=null){return;}{in();if(f==1){if(f==2){f=3;}}x41=p;} } // in();if(f==1){if(f==2){f=3;}}X=p;
 static O x42; static void m42(O p, O q, O[] st, java.util.List<O> l) { if(x42!=null){return;}{in();switch(f){case 1:x42=p;}} } // in();switch(f){case 1:X=p;}
 static O x43; static void m43(O p, O q, O[] st, java.util.List<O> l) { if(x43!=null){return;}{in();switch(f){case 1:x43=p;break;case 2:x43=p;}} } // in();switch(f){case 1:X=p;break;case 2:X=p;}
 static O x44; static void m44(O p, O q, O[] st, java.util.List<O> l) { if(x44!=null){return;}{in();switch(f){case 1:f=2;}x44=p;} } // in();switch(f){case 1:f=2;}X=p;
 static O x45; static void m45(O p, O q, O[] st, java.util.List<O> l) { if(x45!=null){return;}{in();try{x45=p;}finally{f=3;}} } // in();try{X=p;}finally{f=3;}
 static O x46; static void m46(O p, O q, O[] st, java.util.List<O> l) { if(x46!=null){return;}{try{in();}finally{f=3;}x46=p;} } // try{in();}finally{f=3;}X=p;
 static O x47; static void m47(O p, O q, O[] st, java.util.List<O> l) { if(x47!=null){return;}{try{in();}catch(Error e){f=3;}x47=p;} } // try{in();}catch(Error e){f=3;}X=p;
 static O x48; static void m48(O p, O q, O[] st, java.util.List<O> l) { if(x48!=null){return;}{try{in();}catch(Error e){x48=p;}} } // try{in();}catch(Error e){X=p;}
 static O x49; static void m49(O p, O q, O[] st, java.util.List<O> l) { if(x49!=null){return;}{try{in();f=2;}catch(Error e){x49=p;}} } // try{in();f=2;}catch(Error e){X=p;}
 static O x50; static void m50(O p, O q, O[] st, java.util.List<O> l) { if(x50!=null){return;}{in();synchronized(q){x50=p;}} } // in();synchronized(q){X=p;}
 static O x51; static void m51(O p, O q, O[] st, java.util.List<O> l) { if(x51!=null){return;}{in();synchronized(q){f=3;}x51=p;} } // in();synchronized(q){f=3;}X=p;
 static O x52; static void m52(O p, O q, O[] st, java.util.List<O> l) { if(x52!=null){return;}{in();if(f==1){x52=in();}} } // in();if(f==1){X=in();}
 static O x53; static void m53(O p, O q, O[] st, java.util.List<O> l) { if(x53!=null){return;}{int z=f==1?in3():2;x53=p;} } // int z=f==1?in3():2;X=p;
 static O x54; static void m54(O p, O q, O[] st, java.util.List<O> l) { if(x54!=null){return;}{int z=in3()==1?3:2;x54=p;} } // int z=in3()==1?3:2;X=p;
 static O x55; static void m55(O p, O q, O[] st, java.util.List<O> l) { if(x55!=null){return;}{boolean z=in3()==1;x55=p;} } // boolean z=in3()==1;X=p;
 static O x56; static void m56(O p, O q, O[] st, java.util.List<O> l) { if(x56!=null){return;}{boolean z=in3()==1;f=2;x56=p;} } // boolean z=in3()==1;f=2;X=p;
 static O x57; static void m57(O p, O q, O[] st, java.util.List<O> l) { if(x57!=null){return;}{boolean z=in3()==1;if(z){x57=p;}} } // boolean z=in3()==1;if(z){X=p;}
 static O x58; static void m58(O p, O q, O[] st, java.util.List<O> l) { if(x58!=null){return;}{boolean z=!l.isEmpty();x58=p;} } // boolean z=!l.isEmpty();X=p;
 static O x59; static void m59(O p, O q, O[] st, java.util.List<O> l) { if(x59!=null){return;}{String s="a"+f;x59=p;} } // String s="a"+f;X=p;
 static O x60; static void m60(O p, O q, O[] st, java.util.List<O> l) { if(x60!=null){return;}{String s="a"+"b";x60=p;} } // String s="a"+"b";X=p;
 static O x61; static void m61(O p, O q, O[] st, java.util.List<O> l) { if(x61!=null){return;}{Object o=f;x61=p;} } // Object o=f;X=p;
 static O x62; static void m62(O p, O q, O[] st, java.util.List<O> l) { if(x62!=null){return;}{eat(f);x62=p;} } // eat(f);X=p;
 static O x63; static void m63(O p, O q, O[] st, java.util.List<O> l) { if(x63!=null){return;}{Runnable r=()->{};x63=p;} } // Runnable r=()->{};X=p;
 static O x64; static void m64(O p, O q, O[] st, java.util.List<O> l) { if(x64!=null){return;}{Runnable r=p::touch;x64=p;} } // Runnable r=p::touch;X=p;
 static O x65; static void m65(O p, O q, O[] st, java.util.List<O> l) { if(x65!=null){return;}{int[] z={1};x65=p;} } // int[] z={1};X=p;
 static O x66; static void m66(O p, O q, O[] st, java.util.List<O> l) { if(x66!=null){return;}{int z=st.length;x66=p;} } // int z=st.length;X=p;
 static O x67; static void m67(O p, O q, O[] st, java.util.List<O> l) { if(x67!=null){return;}{Object z=st;x67=(O)z;} } // Object z=st;X=(O)z;
 static O x68; static void m68(O p, O q, O[] st, java.util.List<O> l) { if(x68!=null){return;}{Object z=O.class;x68=p;} } // Object z=O.class;X=p;
 static O x69; static void m69(O p, O q, O[] st, java.util.List<O> l) { if(x69!=null){return;}{for(O s:st){}x69=p;} } // for(O s:st){}X=p;
 static O x70; static void m70(O p, O q, O[] st, java.util.List<O> l) { if(x70!=null){return;}{for(Object s:l){}x70=p;} } // for(Object s:l){}X=p;
 static O x71; static void m71(O p, O q, O[] st, java.util.List<O> l) { if(x71!=null){return;}{for(Object s:l){x71=p;}} } // for(Object s:l){X=p;}
 static O x72; static void m72(O p, O q, O[] st, java.util.List<O> l) { if(x72!=null){return;}{for(O s:l){if(s!=null){x72=s;}}} } // for(O s:l){if(s!=null){X=s;}}
 static O x73; static void m73(O p, O q, O[] st, java.util.List<O> l) { if(x73!=null){return;}{for(O s:l){if(s.k==3){x73=s;break;}}} } // for(O s:l){if(s.k==3){X=s;break;}}
 static O x74; static void m74(O p, O q, O[] st, java.util.List<O> l) { if(x74!=null){return;}{for(O s:l){if(s.num()==3){x74=s;break;}}} } // for(O s:l){if(s.num()==3){X=s;break;}}
 static O x75; static void m75(O p, O q, O[] st, java.util.List<O> l) { if(x75!=null){return;}{x75=in();x75.touch();} } // X=in();X.touch();
 static O x76; static void m76(O p, O q, O[] st, java.util.List<O> l) { if(x76!=null){return;}{x76=in();x76.num();} } // X=in();X.num();
 static O x77; static void m77(O p, O q, O[] st, java.util.List<O> l) { if(x77!=null){return;}{x77=in();x77.k=3;} } // X=in();X.k=3;
 static O x78; static void m78(O p, O q, O[] st, java.util.List<O> l) { if(x78!=null){return;}{x78=in();f=x78.k;} } // X=in();f=X.k;
 static O x79; static void m79(O p, O q, O[] st, java.util.List<O> l) { if(x79!=null){return;}{x79=in();x79.self();} } // X=in();X.self();
 static O x80; static void m80(O p, O q, O[] st, java.util.List<O> l) { if(x80!=null){return;}{x80=in();x80.o2=p;} } // X=in();X.o2=p;
 static O x81; static void m81(O p, O q, O[] st, java.util.List<O> l) { if(x81!=null){return;}{x81=O.of();x81.touch();} } // X=O.of();X.touch();
 static O x82; static void m82(O p, O q, O[] st, java.util.List<O> l) { if(x82!=null){return;}{x82=O.of();x82.num();} } // X=O.of();X.num();
 static O x83; static void m83(O p, O q, O[] st, java.util.List<O> l) { if(x83!=null){return;}{x83=O.of();f=x83.k;} } // X=O.of();f=X.k;
 static O x84; static void m84(O p, O q, O[] st, java.util.List<O> l) { if(x84!=null){return;}{x84=O.mk();x84.touch();} } // X=O.mk();X.touch();
 static O x85; static void m85(O p, O q, O[] st, java.util.List<O> l) { if(x85!=null){return;}{x85=O.mk();x85.num();} } // X=O.mk();X.num();
 static O x86; static void m86(O p, O q, O[] st, java.util.List<O> l) { if(x86!=null){return;}{x86=O.mk();f=x86.k;} } // X=O.mk();f=X.k;
 static O x87; static void m87(O p, O q, O[] st, java.util.List<O> l) { if(x87!=null){return;}{x87=p;x87.touch();} } // X=p;X.touch();
 static O x88; static void m88(O p, O q, O[] st, java.util.List<O> l) { if(x88!=null){return;}{x88=new O();x88.num();} } // X=new O();X.num();
 static O x89; static void m89(O p, O q, O[] st, java.util.List<O> l) { if(x89!=null){return;}{x89=new O();f=x89.k;} } // X=new O();f=X.k;
 static O x90; static void m90(O p, O q, O[] st, java.util.List<O> l) { if(x90!=null){return;}{O y=new O();x90=y;x90.num();} } // O y=new O();X=y;X.num();
 static O x91; static void m91(O p, O q, O[] st, java.util.List<O> l) { if(x91!=null){return;}{O y=in();new O();x91=y;x91.num();} } // O y=in();new O();X=y;X.num();
 static O x92; static void m92(O p, O q, O[] st, java.util.List<O> l) { if(x92!=null){return;}{if(f==1){O z=new O();}x92=in();x92.num();} } // if(f==1){O z=new O();}X=in();X.num();
 static O x93; static void m93(O p, O q, O[] st, java.util.List<O> l) { if(x93!=null){return;}{x93=in();O z=x93;} } // X=in();O z=X;
 static O x94; static void m94(O p, O q, O[] st, java.util.List<O> l) { if(x94!=null){return;}{x94=in();eat(x94);} } // X=in();eat(X);
 static O x95; static void m95(O p, O q, O[] st, java.util.List<O> l) { if(x95!=null){return;}{x95=new O();eat(x95);} } // X=new O();eat(X);
 static O x96; static void m96(O p, O q, O[] st, java.util.List<O> l) { if(x96!=null){return;}{x96=in();if(x96.num()==2){f=3;}} } // X=in();if(X.num()==2){f=3;}
 static O x97; static void m97(O p, O q, O[] st, java.util.List<O> l) { if(x97!=null){return;}{x97=in();if(x97==null){x97=p;}} } // X=in();if(X==null){X=p;}
 static O x98; static void m98(O p, O q, O[] st, java.util.List<O> l) { if(x98!=null){return;}{x98=in();if(x98!=null){x98.touch();}} } // X=in();if(X!=null){X.touch();}
 static O x99; static void m99(O p, O q, O[] st, java.util.List<O> l) { if(x99!=null){return;}{x99=new O();if(f==2){x99.touch();}} } // X=new O();if(f==2){X.touch();}
 static O x100; static void m100(O p, O q, O[] st, java.util.List<O> l) { if(x100!=null){return;}{x100=new O();new O();return;} } // X=new O();new O();return;
 static O in() { return new O(); } static int in3() { return f; } static void eat(Object o) { } }
