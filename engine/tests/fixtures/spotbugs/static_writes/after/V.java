package after;
class V { int f;
 static O x0; static O y0; static Integer i0; void m0(O p, Object q, Thread.State st) { x0.touch();x0=p; } // X.touch();X=p;
 static O x1; static O y1; static Integer i1; void m1(O p, Object q, Thread.State st) { x1.touch();x1=null; } // X.touch();X=null;
 static O x2; static O y2; static Integer i2; void m2(O p, Object q, Thread.State st) { x2.touch();if(q==null){x2=p;} } // X.touch();if(q==null){X=p;}
 static O x3; static O y3; static Integer i3; void m3(O p, Object q, Thread.State st) { x3.touch();if(q==null){x3=null;} } // X.touch();if(q==null){X=null;}
 static O x4; static O y4; static Integer i4; void m4(O p, Object q, Thread.State st) { x4.touch();if(p==null){y4=p;}x4=p; } // X.touch();if(p==null){Y=p;}X=p;
 static O x5; static O y5; static Integer i5; void m5(O p, Object q, Thread.State st) { x5.touch();if(p==null){f=1;}x5=p; } // X.touch();if(p==null){f=1;}X=p;
 static O x6; static O y6; static Integer i6; void m6(O p, Object q, Thread.State st) { x6.touch();if(f==1){x6=p;} } // X.touch();if(f==1){X=p;}
 static O x7; static O y7; static Integer i7; void m7(O p, Object q, Thread.State st) { x7.k=3;if(f==1){x7=p;} } // X.k=3;if(f==1){X=p;}
 static O x8; static O y8; static Integer i8; void m8(O p, Object q, Thread.State st) { x8.k=3;if(q==null){x8=p;} } // X.k=3;if(q==null){X=p;}
 static O x9; static O y9; static Integer i9; void m9(O p, Object q, Thread.State st) { x9.k=3;f=2;x9=p; } // X.k=3;f=2;X=p;
 static O x10; static O y10; static Integer i10; void m10(O p, Object q, Thread.State st) { x10.k=3;f=2;x10=null; } // X.k=3;f=2;X=null;
 static O x11; static O y11; static Integer i11; void m11(O p, Object q, Thread.State st) { if(x11.k==3){x11=p;} } // if(X.k==3){X=p;}
 static O x12; static O y12; static Integer i12; void m12(O p, Object q, Thread.State st) { if(x12.k==3){x12=null;} } // if(X.k==3){X=null;}
 static O x13; static O y13; static Integer i13; void m13(O p, Object q, Thread.State st) { if(x13.self()==p){x13=p;} } // if(X.self()==p){X=p;}
 static O x14; static O y14; static Integer i14; void m14(O p, Object q, Thread.State st) { if(x14.self()!=null){x14=p;} } // if(X.self()!=null){X=p;}
 static O x15; static O y15; static Integer i15; void m15(O p, Object q, Thread.State st) { if(x15.bool()){x15=p;} } // if(X.bool()){X=p;}
 static O x16; static O y16; static Integer i16; void m16(O p, Object q, Thread.State st) { if(x16.bool()){x16=null;} } // if(X.bool()){X=null;}
 static O x17; static O y17; static Integer i17; void m17(O p, Object q, Thread.State st) { if(!x17.bool()){x17=null;} } // if(!X.bool()){X=null;}
 static O x18; static O y18; static Integer i18; void m18(O p, Object q, Thread.State st) { if(x18.num()==3){x18=p;} } // if(X.num()==3){X=p;}
 static O x19; static O y19; static Integer i19; void m19(O p, Object q, Thread.State st) { O k=x19.self();x19=p; } // O k=X.self();X=p;
 static O x22; static O y22; static Integer i22; void m22(O p, Object q, Thread.State st) { O k=x22;k.touch();if(q==null){x22=p;} } // O k=X;k.touch();if(q==null){X=p;}
 static O x23; static O y23; static Integer i23; void m23(O p, Object q, Thread.State st) { if(x23!=null){if(q==null){x23=p;}} } // if(X!=null){if(q==null){X=p;}}
 static O x24; static O y24; static Integer i24; void m24(O p, Object q, Thread.State st) { if(x24!=null){if(f==1){x24=p;}} } // if(X!=null){if(f==1){X=p;}}
 static O x27; static O y27; static Integer i27; void m27(O p, Object q, Thread.State st) { if(x27!=null){x27.touch();x27=p;} } // if(X!=null){X.touch();X=p;}
 static O x28; static O y28; static Integer i28; void m28(O p, Object q, Thread.State st) { if(x28==null){if(f==1){x28=p;}} } // if(X==null){if(f==1){X=p;}}
 static O x29; static O y29; static Integer i29; void m29(O p, Object q, Thread.State st) { if(x29==null){if(q==null){x29=p;}} } // if(X==null){if(q==null){X=p;}}
 static O x30; static O y30; static Integer i30; void m30(O p, Object q, Thread.State st) { if(x30==null){x30=p;}x30=p; } // if(X==null){X=p;}X=p;
 static O x31; static O y31; static Integer i31; void m31(O p, Object q, Thread.State st) { if(x31==null){x31=p;}x31=null; } // if(X==null){X=p;}X=null;
 static O x32; static O y32; static Integer i32; void m32(O p, Object q, Thread.State st) { if(x32==null){x32=in();}x32=null; } // if(X==null){X=in();}X=null;
 static O x33; static O y33; static Integer i33; void m33(O p, Object q, Thread.State st) { if(x33==null){x33=in();}x33=p; } // if(X==null){X=in();}X=p;
 static O x34; static O y34; static Integer i34; void m34(O p, Object q, Thread.State st) { if(x34==null){x34=new O();}x34=p; } // if(X==null){X=new O();}X=p;
 static O x35; static O y35; static Integer i35; void m35(O p, Object q, Thread.State st) { if(x35==null){x35=new O();}x35=null; } // if(X==null){X=new O();}X=null;
 static O x36; static O y36; static Integer i36; void m36(O p, Object q, Thread.State st) { if(x36==null){x36=new O();}if(x36==null){x36=p;} } // if(X==null){X=new O();}if(X==null){X=p;}
 static O x37; static O y37; static Integer i37; void m37(O p, Object q, Thread.State st) { if(x37==null){x37=p;}if(x37==null){x37=p;} } // if(X==null){X=p;}if(X==null){X=p;}
 static O x38; static O y38; static Integer i38; void m38(O p, Object q, Thread.State st) { if(x38==null){f=1;}if(x38==null){x38=p;} } // if(X==null){f=1;}if(X==null){X=p;}
 static O x39; static O y39; static Integer i39; void m39(O p, Object q, Thread.State st) { if(x39==null){y39=p;}if(x39==null){x39=p;} } // if(X==null){Y=p;}if(X==null){X=p;}
 static O x40; static O y40; static Integer i40; void m40(O p, Object q, Thread.State st) { x40=new O();x40=null; } // X=new O();X=null;
 static O x41; static O y41; static Integer i41; void m41(O p, Object q, Thread.State st) { f=1;if(x41!=null){f=2;}x41=null; } // f=1;if(X!=null){f=2;}X=null;
 static O x42; static O y42; static Integer i42; void m42(O p, Object q, Thread.State st) { if(x42==null){x42=new O();x42=p;} } // if(X==null){X=new O();X=p;}
 static O x43; static O y43; static Integer i43; void m43(O p, Object q, Thread.State st) { if(x43==null){x43=p;x43=null;} } // if(X==null){X=p;X=null;}
 static O x44; static O y44; static Integer i44; void m44(O p, Object q, Thread.State st) { if(x44==null){x44=p;x44=p;} } // if(X==null){X=p;X=p;}
 static O x45; static O y45; static Integer i45; void m45(O p, Object q, Thread.State st) { if(x45==null){x45=null;x45=p;} } // if(X==null){X=null;X=p;}
 static O x46; static O y46; static Integer i46; void m46(O p, Object q, Thread.State st) { if(x46!=null){x46=null;x46=p;} } // if(X!=null){X=null;X=p;}
 static O x47; static O y47; static Integer i47; void m47(O p, Object q, Thread.State st) { if(x47!=null){x47=p;x47=null;} } // if(X!=null){X=p;X=null;}
 static O x48; static O y48; static Integer i48; void m48(O p, Object q, Thread.State st) { if(x48!=null){x48=p;x48=p;} } // if(X!=null){X=p;X=p;}
 static O x49; static O y49; static Integer i49; void m49(O p, Object q, Thread.State st) { if(x49!=null){x49=null;if(x49==null){x49=p;}} } // if(X!=null){X=null;if(X==null){X=p;}}
 static O x50; static O y50; static Integer i50; void m50(O p, Object q, Thread.State st) { if(x50!=null){x50=null;}if(x50==null){x50=p;} } // if(X!=null){X=null;}if(X==null){X=p;}
 static O x51; static O y51; static Integer i51; void m51(O p, Object q, Thread.State st) { if(x51!=null){x51=null;}x51=p; } // if(X!=null){X=null;}X=p;
 static O x52; static O y52; static Integer i52; void m52(O p, Object q, Thread.State st) { if(x52==null){}if(x52==null){x52=p;} } // if(X==null){}if(X==null){X=p;}
 static O x53; static O y53; static Integer i53; void m53(O p, Object q, Thread.State st) { if(x53==null){x53=p;if(x53==null){x53=p;}} } // if(X==null){X=p;if(X==null){X=p;}}
 static O x54; static O y54; static Integer i54; void m54(O p, Object q, Thread.State st) { if(x54==null){x54=p;if(x54!=null){x54=null;}} } // if(X==null){X=p;if(X!=null){X=null;}}
 static O x55; static O y55; static Integer i55; void m55(O p, Object q, Thread.State st) { if(x55==null){x55=p;if(x55!=null){x55=p;}} } // if(X==null){X=p;if(X!=null){X=p;}}
 static O x56; static O y56; static Integer i56; void m56(O p, Object q, Thread.State st) { if(x56==null){y56=p;x56=p;} } // if(X==null){Y=p;X=p;}
 static O x57; static O y57; static Integer i57; void m57(O p, Object q, Thread.State st) { if(x57==null){y57=null;x57=p;} } // if(X==null){Y=null;X=p;}
 static O x58; static O y58; static Integer i58; void m58(O p, Object q, Thread.State st) { if(x58==null&&y58==null){y58=p;x58=p;} } // if(X==null&&Y==null){Y=p;X=p;}
 static O x59; static O y59; static Integer i59; void m59(O p, Object q, Thread.State st) { if(x59==null&&y59!=null){y59=p;x59=p;} } // if(X==null&&Y!=null){Y=p;X=p;}
 static O x60; static O y60; static Integer i60; void m60(O p, Object q, Thread.State st) { if(x60!=null&&y60==null){y60=p;x60=p;} } // if(X!=null&&Y==null){Y=p;X=p;}
 static O x61; static O y61; static Integer i61; void m61(O p, Object q, Thread.State st) { if(x61!=null&&y61!=null){y61=null;x61=null;} } // if(X!=null&&Y!=null){Y=null;X=null;}
 static O x62; static O y62; static Integer i62; void m62(O p, Object q, Thread.State st) { if(x62!=null){O k=y62;y62=x62;x62=k;} } // if(X!=null){O k=Y;Y=X;X=k;}
 static O x63; static O y63; static Integer i63; void m63(O p, Object q, Thread.State st) { if(x63==null){i63=in3();} } // if(X==null){I=in3();}
 static O x64; static O y64; static Integer i64; void m64(O p, Object q, Thread.State st) { if(x64==null){i64=in3();x64=p;} } // if(X==null){I=in3();X=p;}
 static O x65; static O y65; static Integer i65; void m65(O p, Object q, Thread.State st) { if(x65==null){x65=in();x65=p;} } // if(X==null){X=in();X=p;}
 static O x66; static O y66; static Integer i66; void m66(O p, Object q, Thread.State st) { f=x66.k;x66=p; } // f=X.k;X=p;
 static O x67; static O y67; static Integer i67; void m67(O p, Object q, Thread.State st) { f=x67.k;x67=null; } // f=X.k;X=null;
 static O x68; static O y68; static Integer i68; void m68(O p, Object q, Thread.State st) { f=x68.num();x68=p; } // f=X.num();X=p;
 static O x69; static O y69; static Integer i69; void m69(O p, Object q, Thread.State st) { f=x69.num();x69=null; } // f=X.num();X=null;
 static O x70; static O y70; static Integer i70; void m70(O p, Object q, Thread.State st) { if(x70==p){x70=null;} } // if(X==p){X=null;}
 static O x71; static O y71; static Integer i71; void m71(O p, Object q, Thread.State st) { if(x71==null){return;}x71=null; } // if(X==null){return;}X=null;
 static O x72; static O y72; static Integer i72; void m72(O p, Object q, Thread.State st) { if(x72==null){return;}x72=p; } // if(X==null){return;}X=p;
 static O x73; static O y73; static Integer i73; void m73(O p, Object q, Thread.State st) { if(x73==null){return;}x73.touch();x73=p; } // if(X==null){return;}X.touch();X=p;
 static O x74; static O y74; static Integer i74; void m74(O p, Object q, Thread.State st) { if(x74==null){return;}x74.touch();x74=null; } // if(X==null){return;}X.touch();X=null;
 static O x75; static O y75; static Integer i75; void m75(O p, Object q, Thread.State st) { if(x75==null){return;}if(x75.bool()){x75=null;} } // if(X==null){return;}if(X.bool()){X=null;}
 static O x76; static O y76; static Integer i76; void m76(O p, Object q, Thread.State st) { while(x76!=null){x76=null;} } // while(X!=null){X=null;}
 static O x78; static O y78; static Integer i78; void m78(O p, Object q, Thread.State st) { while(x78==null){x78=in();} } // while(X==null){X=in();}
 static O x79; static O y79; static Integer i79; void m79(O p, Object q, Thread.State st) { do{x79=in();}while(x79==null); } // do{X=in();}while(X==null);
 static O x80; static O y80; static Integer i80; void m80(O p, Object q, Thread.State st) { for(O k=x80;k!=null;k=k.o2){x80=k;} } // for(O k=X;k!=null;k=k.o2){X=k;}
 static O x81; static O y81; static Integer i81; void m81(O p, Object q, Thread.State st) { try{x81.touch();}finally{x81=null;} } // try{X.touch();}finally{X=null;}
 static O x82; static O y82; static Integer i82; void m82(O p, Object q, Thread.State st) { if(x82!=null){try{x82.touch();}finally{x82=null;}} } // if(X!=null){try{X.touch();}finally{X=null;}}
 static O x83; static O y83; static Integer i83; void m83(O p, Object q, Thread.State st) { if(x83!=null){try{x83.touch();}catch(RuntimeException e){}x83=null;} } // if(X!=null){try{X.touch();}catch(RuntimeException e){}X=null;}
 static O x84; static O y84; static Integer i84; void m84(O p, Object q, Thread.State st) { if(x84!=null){try{x84.touch();}catch(RuntimeException e){}x84=p;} } // if(X!=null){try{X.touch();}catch(RuntimeException e){}X=p;}
 static O x85; static O y85; static Integer i85; void m85(O p, Object q, Thread.State st) { O k=x85==null?in():x85;x85=k; } // O k=X==null?in():X;X=k;
 static O x86; static O y86; static Integer i86; void m86(O p, Object q, Thread.State st) { O k=x86!=null?x86:p;x86=k; } // O k=X!=null?X:p;X=k;
 static O x87; static O y87; static Integer i87; void m87(O p, Object q, Thread.State st) { x87=x87!=null?x87:in(); } // X=X!=null?X:in();
 static O x88; static O y88; static Integer i88; void m88(O p, Object q, Thread.State st) { x88=x88==null?in():x88; } // X=X==null?in():X;
 static O x89; static O y89; static Integer i89; void m89(O p, Object q, Thread.State st) { x89=x89==null?p:null; } // X=X==null?p:null;
 static O x90; static O y90; static Integer i90; void m90(O p, Object q, Thread.State st) { x90=x90!=null?p:null; } // X=X!=null?p:null;
 static O x91; static O y91; static Integer i91; void m91(O p, Object q, Thread.State st) { x91=f==1?p:x91; } // X=f==1?p:X;
 static O x92; static O y92; static Integer i92; void m92(O p, Object q, Thread.State st) { O k=x92!=null?x92:in();if(k!=null){x92=k;} } // O k=X!=null?X:in();if(k!=null){X=k;}
 static O x93; static O y93; static Integer i93; void m93(O p, Object q, Thread.State st) { O k=x93;if(k==null){k=in();x93=k;} } // O k=X;if(k==null){k=in();X=k;}
 static O x94; static O y94; static Integer i94; void m94(O p, Object q, Thread.State st) { O k=x94;if(k==null){x94=k=in();} } // O k=X;if(k==null){X=k=in();}
 static O x95; static O y95; static Integer i95; void m95(O p, Object q, Thread.State st) { O k=x95;if(k==null){x95=k=new O();} } // O k=X;if(k==null){X=k=new O();}
 static O x96; static O y96; static Integer i96; void m96(O p, Object q, Thread.State st) { O k=x96;if(k==null){synchronized(this){x96=p;}} } // O k=X;if(k==null){synchronized(this){X=p;}}
 static O x97; static O y97; static Integer i97; void m97(O p, Object q, Thread.State st) { if(x97 instanceof O){x97=null;} } // if(X instanceof O){X=null;}
 static O x98; static O y98; static Integer i98; void m98(O p, Object q, Thread.State st) { if(x98 instanceof O){x98=p;} } // if(X instanceof O){X=p;}
 static O x99; static O y99; static Integer i99; void m99(O p, Object q, Thread.State st) { if(x99 instanceof O z){x99=null;} } // if(X instanceof O z){X=null;}
 static O x100; static O y100; static Integer i100; void m100(O p, Object q, Thread.State st) { if(x100.equals(p)){x100=null;} } // if(X.equals(p)){X=null;}
 static O x101; static O y101; static Integer i101; void m101(O p, Object q, Thread.State st) { if(p.equals(x101)){x101=null;} } // if(p.equals(X)){X=null;}
 static O x102; static O y102; static Integer i102; void m102(O p, Object q, Thread.State st) { if(x102!=null&&x102.bool()){x102=null;} } // if(X!=null&&X.bool()){X=null;}
 static O x103; static O y103; static Integer i103; void m103(O p, Object q, Thread.State st) { if(x103!=null&&x103.num()>3){x103=null;} } // if(X!=null&&X.num()>3){X=null;}
 static O x104; static O y104; static Integer i104; void m104(O p, Object q, Thread.State st) { if(x104!=null&&x104.num()>3){x104=p;} } // if(X!=null&&X.num()>3){X=p;}
 static O x105; static O y105; static Integer i105; void m105(O p, Object q, Thread.State st) { if(x105!=null&&x105.self()!=null){x105=null;} } // if(X!=null&&X.self()!=null){X=null;}
 static O x106; static O y106; static Integer i106; void m106(O p, Object q, Thread.State st) { if(x106==null||x106.bool()){x106=p;} } // if(X==null||X.bool()){X=p;}
 static O x107; static O y107; static Integer i107; void m107(O p, Object q, Thread.State st) { if(x107==null||x107.k>3){x107=p;} } // if(X==null||X.k>3){X=p;}
 static O x108; static O y108; static Integer i108; void m108(O p, Object q, Thread.State st) { switch(f){case 1:x108=p;} } // switch(f){case 1:X=p;}
 static O x109; static O y109; static Integer i109; void m109(O p, Object q, Thread.State st) { switch(st){case NEW:x109=p;} } // switch(st){case NEW:X=p;}
 static O x110; static O y110; static Integer i110; void m110(O p, Object q, Thread.State st) { switch(st){case NEW->x110=p;default->{}} } // switch(st){case NEW->X=p;default->{}}
 static O x111; static O y111; static Integer i111; void m111(O p, Object q, Thread.State st) { switch(st){case NEW:x111=null;} } // switch(st){case NEW:X=null;}
 O in() { return null; } int in3() { return 3; } }
class O { int k; O o2; O touch() { k++; return this; } O self() { return this; } boolean bool() { return k == 1; } int num() { return k; } }
