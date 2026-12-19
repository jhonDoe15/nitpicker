package p;
import java.util.*;
public class A {
    interface I {} interface J extends I {} interface K {} interface M {}
    static class S0 implements K {}
    static class S1 extends S0 implements J, M {}
    static class X1 extends S1 implements I, K {}
    static class X2 extends S1 implements K, M {}
    static class X3 extends ArrayList<String> implements Collection<String>, Cloneable {}
    static class X4 extends ArrayList<String> implements Iterable<String>, Cloneable {}
    static class X5 extends LinkedHashMap<String,String> implements Map<String,String> {}
}
