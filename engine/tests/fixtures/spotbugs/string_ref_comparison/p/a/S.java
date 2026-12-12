package p.a;

import java.util.*;

public class S {
    static final String K = "k";
    String f;
    static String sf;

    boolean twoParams(String a, String b) {
        return a == b;
    }

    boolean paramLiteral(String a) {
        return a == "x";
    }

    boolean literalParam(String a) {
        return "x" == a;
    }

    boolean paramConst(String a) {
        return a == K;
    }

    boolean localLiteral() {
        String a = new String("y");
        return a == "x";
    }

    boolean twoLocals(String q) {
        String a = q.trim();
        String b = q.substring(1);
        return a == b;
    }

    boolean fieldParam(String a) {
        return f == a;
    }

    boolean fieldLiteral() {
        return f == "x";
    }

    boolean staticFieldLiteral() {
        return sf == "x";
    }

    boolean callCall(String q) {
        return q.trim() == q.toLowerCase();
    }

    boolean neq(String a) {
        return a != "x";
    }

    boolean nullCmp(String a) {
        return a == null;
    }

    boolean interned(String a) {
        return a.intern() == "x";
    }

    boolean objectString(Object o, String a) {
        return o == a;
    }

    boolean objectLiteral(Object o) {
        return o == "x";
    }

    boolean ifStmt(String a, String b) {
        if (a == b) {
            return true;
        }
        return false;
    }

    boolean twoInOne(String a, String b) {
        return a == "x" || b == "y";
    }

    boolean equalsNull(Object o) {
        return o.equals(null);
    }

    boolean strEqualsNull(String s) {
        return s.equals(null);
    }

    boolean intEqualsNull(Integer s) {
        return s.equals(null);
    }

    boolean boxed(Integer a, Integer b) {
        return a == b;
    }

    boolean boxedLong(Long a, Long b) {
        return a == b;
    }

    boolean boxedLocals() {
        Integer a = Integer.valueOf(1000);
        Integer b = Integer.valueOf(1000);
        return a == b;
    }

    boolean boxedDouble(Double a, Double b) {
        return a == b;
    }

    boolean boxedNumberObj(Integer a, Number b) {
        return a == b;
    }

    boolean unrelated(String a, Integer b) {
        return (Object) a == (Object) b;
    }

    boolean unrelatedLocals(List<String> l, Map<String, String> m) {
        Object a = new ArrayList<String>();
        Object b = new HashMap<String, String>();
        return a == b;
    }

    boolean unrelatedClasses(StringBuilder a, Thread b) {
        return (Object) a == b;
    }

    boolean enums(Thread.State a, Thread.State b) {
        return a == b;
    }

    boolean dates(Date a, Date b) {
        return a == b;
    }

    boolean objects(Object a, Object b) {
        return a == b;
    }
}
