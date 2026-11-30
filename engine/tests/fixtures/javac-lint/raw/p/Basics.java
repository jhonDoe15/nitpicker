package p;

import java.util.ArrayList;
import java.util.Collections;
import java.util.Comparator;
import java.util.List;
import java.util.Map;
import java.util.Set;
import java.util.function.BiFunction;

public class Basics {
    List field;
    static Map table;
    List<List> nested;
    List<? extends List> upper;
    List<? super ArrayList> lower;
    List[] array;
    List<String>[] genericArray;
    Map.Entry entry;
    Map.Entry<String, String> typedEntry;

    List ret() {
        return null;
    }

    void param(List first, Set<String> second, Map<String, List> third) {
        List local = new ArrayList();
        List<String> typed = new ArrayList<>();
        var inferred = new ArrayList<String>();
        ArrayList[] made = new ArrayList[3];
        Comparable anon = new Comparable() {
            public int compareTo(Object other) {
                return 0;
            }
        };
        Object cast = (List) first;
        boolean plain = first instanceof List;
        Class<?> literal = List.class;
        java.util.function.Supplier<?> supplier = ArrayList::new;
        List<String> none = List.of();
        List<List> call = Collections.<List>emptyList();
        BiFunction<List, List, List> fn = (List a, List b) -> a;
        for (List each : new ArrayList<List>()) {
            System.out.println(each);
        }
        if (cast instanceof List l) {
            System.out.println(l);
        }
        Comparator<String> cmp = (String a, String b) -> 0;
    }

    <T extends List> T bounded(T value) {
        return value;
    }

    <T extends Comparable<T> & java.io.Serializable> T fine(T value) {
        return value;
    }

    <T extends Comparable> T rawBound(T value) {
        return value;
    }
}
