package p.d;

import java.util.*;
import java.util.function.*;

public class F {
    String f;
    String g;
    static final String K = "k";

    boolean reassignedDyn(String p) {
        p = p.trim();
        return p == f;
    }

    boolean reassignedField(String p) {
        p = f;
        return p == g;
    }

    boolean ternaryParams(boolean c, String p, String q) {
        String a = c ? p : q;
        return a == f;
    }

    boolean ternaryParamLit(boolean c, String p) {
        String a = c ? p : "x";
        return a == f;
    }

    boolean ternaryLitLit(boolean c) {
        String a = c ? "y" : "x";
        return a == f;
    }

    boolean ifMerge(boolean c, String p) {
        String a = f;
        if (c) {
            a = p;
        }
        return a == g;
    }

    boolean ifMergeDyn(boolean c, String p) {
        String a = f;
        if (c) {
            a = p.trim();
        }
        return a == g;
    }

    Predicate<String> lambdaParam() {
        return s -> s == f;
    }

    Supplier<Boolean> lambdaCaptured(String p) {
        return () -> p == f;
    }

    Object anonCaptured(String p) {
        return new Object() {
            boolean x() {
                return p == f;
            }
        };
    }

    boolean loop(List<String> l) {
        for (String s : l) {
            if (s == f) {
                return true;
            }
        }
        return false;
    }

    boolean twice(String p) {
        if (p == f) {
            return true;
        }
        return p == g;
    }

    <T> boolean generic(T t, String p) {
        return t == p;
    }

    <T> boolean genericField(T t) {
        return t == f;
    }

    <T extends CharSequence> boolean genericBound(T t) {
        return t == f;
    }

    boolean arrayElement(String[] ps) {
        return ps[0] == f;
    }

    F(String p, String q) {
        boolean b = p == q;
    }

    static boolean staticParams(String p, String q) {
        return p == q;
    }

    boolean varargs(String... ps) {
        return ps[0] == f;
    }

    boolean nullOr(String p) {
        return p == null || p == f;
    }

    @Override
    public boolean equals(Object o) {
        F other = (F) o;
        return this.f == other.f;
    }

    boolean assertion(String p) {
        assert p == f;
        return true;
    }

    boolean multiLine(String p) {
        return p
            ==
            f;
    }

    boolean multiLine2(String p) {
        if (g.length() > 1
            && p == f) {
            return true;
        }
        return false;
    }

    boolean concatParam(String p) {
        return (p + "x") == p;
    }

    boolean mapGet(Map<String, Integer> m, Integer n) {
        return m.get("a") == n;
    }

    boolean deadCode(String p) {
        if (p == f) {
        }
        return true;
    }

    boolean whileLoop(String p) {
        while (p != f) {
            p = g;
        }
        return true;
    }

    boolean switchStr(String p) {
        switch (p) {
            case "a":
                return true;
            default:
                return false;
        }
    }

    boolean nestedCall(String p) {
        return Objects.requireNonNull(p) == f;
    }

    boolean afterNullCheck(String p) {
        if (p == null) {
            return false;
        }
        return p == f;
    }

    boolean localNull() {
        String a = null;
        return a == f;
    }

    boolean constField() {
        return K == f;
    }

    boolean otherClassConst() {
        return Locale.ENGLISH.getLanguage() == f;
    }

    boolean sameLineTwo(String p, String q) {
        return p == f && q == g;
    }
}
