package org.example.beans;

import java.io.Serializable;
import java.util.List;
import java.util.Map;
import lombok.*;

class Plain { private int a; int b; public String c; static int d; transient int e; final int f = 1; }
class Good implements Serializable {
    private int a; private Boolean b; private boolean c; private List<String> d; private int[] e; private Missing g; private int h[]; private Good self;
    public int getA() { return a; } public void setA(int a) { }
    public Boolean isB() { return b; } public void setB(Boolean b) { }
    public boolean getC() { return c; } public void setC(boolean c) { }
    public List<String> getD() { return d; } public void setD(List<String> d) { }
    public int[] getE() { return e; } public void setE(int[] e) { } public int getE(int i) { return 1; } public void setE(int i, int v) { }
    public Missing getG() { return g; } public void setG(Missing g) { }
    public int[] getH() { return h; } public void setH(int... h) { }
    public Good getSelf() { return null; } public void setSelf(Good g) { }
}
class Bad {
    private int a; private List<String> d; private int[] e; private String s; private Map.Entry<String, ? extends Number>[] w; private Missing<String> miss; private Boolean bo;
    Bad(int x) { }
    public long getA() { return 1; } public void setA(int a, int b) { }
    public List<Integer> getD() { return null; } public void setD(List<Integer> d) { }
    public int[] getE() { return e; } public void setE(int[] e) { } public long getE(int i) { return 1; } public void setE(int i, long v) { }
    public void getS() { } public Object isS() { return null; }
    public Object getW() { return null; } public void setW() { }
    public Object getMiss() { return null; }
    public boolean getBo() { return true; }
    public String getNone() { return null; } public void setNone(Integer i) { }
    public void getVoid() { } public void setVoid(Integer i) { }
    public String issue() { return null; } public void set(String s) { } public String get() { return null; } public String is(int i) { return null; }
    public String getMany(String i) { return null; } public String getMany(int i) { return null; } public void setMany(int i, String s) { } public Object getMany() { return null; } public void setMany(Object o) { }
}
class Ctor { Ctor() { } Ctor(int a) { } private int x, y; int getX(Ctor this) { return x; } }
@Data class L1 { private int a; L1(int x) { } }
@lombok.Data class L2 { private int a; }
@Getter class L3 { private int a; }
@Setter class L4 { private int a; }
@Getter @Setter class L5 { private int a; private int b; public long getB() { return 1; } }
class L6 { @Getter private int a; @Setter private int b; @Getter @Setter private int c; @lombok.Getter int d; }
interface I { int getA(); void setA(String s); int X = 1; }
class Outer<T> { T t; T getT() { return t; } void setT(T t) { } class In { T u; Outer<T>.In v; In w; T getU() { return null; } Object getV() { return null; } Object getW() { return null; } } enum E { A; int q; } record R(int z) { } }
class Case { int url; int URL; String éa; String getÉa() { return null; } int getUrl() { return 1; } int getURL() { return 1; } void setUrl(int x) { } }
abstract class Ann { @Deprecated String a; abstract @Deprecated String getA(); java.lang.String b; String getB() { return null; } @SuppressWarnings("PMD.InvalidJavaBean") String c; }
class Dup { int getA() { return 1; } long getA(String... x) { return 1; } long isA() { return 1; } void setA(int a) { } void setA(long a) { } }
