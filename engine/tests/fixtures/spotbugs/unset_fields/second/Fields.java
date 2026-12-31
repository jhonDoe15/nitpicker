package second;
class A1 {
    private String alpha;
    int r0() {
        return alpha.length();
    }
}
class A2 {
    private String beta1;
    int r0() {
        return beta1.length();
    }
    private String beta2;
    int r1() {
        return beta2.length();
    }
}
class A3 {
    private String g1x;
    int r0() {
        return g1x.length();
    }
    private String g2x;
    int r1() {
        return g2x.length();
    }
    private String g3x;
    int r2() {
        return g3x.length();
    }
}
class A4 {
    private String d1x;
    int r0() {
        return d1x.length();
    }
    private String d2x;
    int r1() {
        return d2x.length();
    }
    private String d3x;
    int r2() {
        return d3x.length();
    }
    private String d4x;
    int r3() {
        return d4x.length();
    }
}
class A5 {
    private String e1x;
    int r0() {
        return e1x.length();
    }
    private String e2x;
    int r1() {
        return e2x.length();
    }
    private String e3x;
    int r2() {
        return e3x.length();
    }
    private String e4x;
    int r3() {
        return e4x.length();
    }
    private String e5x;
    int r4() {
        return e5x.length();
    }
}
class B1 {
    private String a;
    int r0() {
        return a.length();
    }
}
class B2 {
    private String b;
    int r0() {
        return b.length();
    }
}
class B3 {
    private String f0;
    int r0() {
        return f0.length();
    }
}
class B4 {
    private String f1;
    int r0() {
        return f1.length();
    }
}
class B5 {
    private String zz;
    int r0() {
        return zz.length();
    }
}
class C1 {
    private String refl;
    int r0() {
        return refl.length();
    }
    String n = "refl";
    String m() {
        return n;
    }
}
class C2 {
    private String refl2;
    int r0() {
        return refl2.length();
    }
}
class C3 {
    void f() {
        System.out.println("refl2");
        System.out.println("say refl3 it");
    }
}
class C4 {
    private String refl3;
    int r0() {
        return refl3.length();
    }
}
class C5 {
    private String cal;
    int r0() {
        return cal.length();
    }
}
class C6 {
    void cal() {
    }
}
@Deprecated class D0 {
    private String depr;
    int r() {
        return depr.length();
    }
}
class D1 {
    @Deprecated private String depq;
    int r() {
        return depq.length();
    }
}
class D2 {
    private String _und;
    int r() {
        return _und.length();
    }
}
class D3 {
    private String nul;
    void w() {
        nul = null;
    }
    int r() {
        return nul.length();
    }
}
class D4 {
    private java.util.List<String> lis;
    String r2() {
        for (String s : lis) return s;
        return null;
    }
    private Object obj;
    Object r3() {
        return obj;
    }
}
class D5 {
    private String[] arr;
    int r() {
        return arr.length;
    }
    private int[] ar2;
    int r2() {
        return ar2[0];
    }
}
class D6 {
    private static String sta;
    int r() {
        return sta.length();
    }
    static String stb;
    int r2() {
        return stb.length();
    }
}
class D7 {
    public static String stc;
    int r() {
        return stc.length();
    }
    private static String std = null;
    int r2() {
        return std.length();
    }
}
class D8 {
    private long lon;
    long r() {
        return lon;
    }
    private int in;
    int q() {
        return in;
    }
    private boolean boo;
    boolean z() {
        return boo;
    }
}
class D9 {
    private int iz = 0;
    int r() {
        return iz;
    }
    private int iw;
    void w() {
        iw = 0;
    }
    int q() {
        return iw;
    }
}
class E1 {
    private final String fin = null;
    int r() {
        return fin.length();
    }
    final String fi2;
    E1() {
        fi2 = null;
    }
    int r2() {
        return fi2.length();
    }
}
class E2 {
    private transient String tra;
    int r() {
        return tra.length();
    }
    private volatile String vol;
    int q() {
        return vol.length();
    }
}
class E3 {
    private String chk;
    int r() {
        if (chk != null) return chk.length();
        return 0;
    }
    private String ch2;
    int r2() {
        return ch2 == null ? 0 : ch2.length();
    }
}
class E4 {
    private String ch3;
    int r() {
        if (ch3 == null) throw new RuntimeException();
        return ch3.length();
    }
    private String ch4;
    int r2() {
        return ch4 == null ? 0 : 1;
    }
    int r3() {
        return ch4.length();
    }
}
class E5 {
    private String un1;
    private Integer un2;
    void z() {
        un2++;
    }
}
class E6 {
    private int cnt;
    void z() {
        cnt++;
    }
    int q() {
        return cnt;
    }
    private int[] ar3;
    void t() {
        ar3[0] = 1;
    }
    private String con;
    void u() {
        con += "x";
    }
}
