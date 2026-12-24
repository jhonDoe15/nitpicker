package n;

import java.util.ArrayList;
import java.util.List;

class KeptBranches {
    static void take(List<String> value) {
    }

    void redundant(int k, boolean f, List raw, List<String> names) {
        List<?> wild = (List) (f ? raw : names);
        List<? extends CharSequence> bounded = (List) (f ? raw : names);
        List<String> fits = (List) (f ? raw : names);
        List<String> nested = (List) (f ? (f ? raw : names) : names);
        List<String> chosen = (List) switch (k) { case 1 -> raw; default -> names; };
        Object[] held = { (List) (f ? raw : names) };
        take((List) (f ? raw : new ArrayList<>()));
    }
}
