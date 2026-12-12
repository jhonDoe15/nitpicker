package p.c;

import java.util.Arrays;
import java.util.List;

public class U {
    String asList(int a) {
        return String.format("%s a\n", Arrays.asList(a, a));
    }

    String listOf(int a) {
        return String.format("%s b\n", List.of(a, a));
    }

    String intArray(int a) {
        return String.format("%s c\n", a, new int[] {a});
    }

    String stringArray(int a) {
        return String.format("%s d\n", a, new String[] {"x"});
    }

    String stringArrayDirect() {
        return String.format("%s e\n", (Object[]) new String[] {"x"});
    }

    String twoDim(int a) {
        return String.format("%s f\n", a, new int[2][2]);
    }

    String innerFormatAfter(int a) {
        return String.format("%s g\n", a, "%d".formatted(a));
    }

    String ternaryArg(int a, boolean b) {
        return String.format("%s h\n", b ? a : 0);
    }

    String sizedVar(int n) {
        return String.format("%s i\n", new Object[n]);
    }

    String emptyInline() {
        return String.format("%s j\n", new Object[] {});
    }

    String stringFormatNoArray(String s) {
        return String.format("%s k\n", (Object) s);
    }

    String lambdaArg(int a) {
        return String.format("%s l\n", (Runnable) () -> String.format("%d m\n", a));
    }

    String concatArg(int a, String s) {
        return String.format("%s n\n", s + a);
    }

    String switchArg(int a, String s) {
        return String.format("%s o\n", switch (s) { case "x" -> 1; default -> 2; });
    }

    String instanceofArg(Object o) {
        return String.format("%s p\n", o instanceof String q ? q : "");
    }
}
