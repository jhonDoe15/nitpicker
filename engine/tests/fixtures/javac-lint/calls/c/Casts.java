package c;

import java.util.ArrayList;
import java.util.Collection;
import java.util.List;
import java.util.Set;

interface P<A> {}
interface Q<A, B> extends P<A> {}
interface R<A> extends P<A> {}
interface S<A> {}
interface M<A> extends P<List<A>> {}
interface N<A extends Number> extends P<A> {}
interface F<A extends Number> {}
interface St extends P<String> {}
interface Text<A> extends St {}
interface D<A> extends P<A[]> {}
interface W<A> extends Q<A, A> {}
interface Wild<A> extends P<List<? extends A>> {}

class Casts<K, V, T extends Number, U extends K, X extends Number & Runnable, L extends List<K>> {
    Object r;

    void related(Q<K, V> q, P<K> p, P<? extends K> pe, P<?> pw, P<List<K>> pl, P<List<? extends K>> ple, M<K> m) {
        r = (S<K>) q;
        r = (M<K>) pl;
        r = (M<V>) pl;
        r = (Wild<K>) ple;
        r = (Wild<V>) ple;
        r = (R<K>) pe;
        r = (R<? extends K>) pe;
        r = (R<? extends K>) p;
        r = (R<? super K>) p;
        r = (R<Object>) pe;
        r = (R<K>) pw;
        r = (P<K>) m;
        r = (P<List<K>>) m;
        r = (P<V>) p;
        r = (P<? extends Object>) p;
        r = (P<? extends V>) p;
        r = (P<U>) p;
        r = (Q<K, ?>) p;
        r = (W<K>) p;
        r = (P<Object>) pw;
    }

    void bounds(P<U> pu, P<T> pt, P<Integer> pi, P<? extends Integer> pei, P<? super Number> psn, P<? super Integer> psi) {
        r = (P<? extends K>) pu;
        r = (R<? extends Number>) pt;
        r = (R<? extends Number>) pi;
        r = (R<? extends Number>) pei;
        r = (R<? super Integer>) psn;
        r = (R<? super Number>) psi;
        r = (R<? extends Number>) psi;
        r = (N<? extends Number>) pi;
        r = (N<T>) pt;
        r = (R<? super Integer>) pi;
        r = (R<? super Integer>) pt;
        r = (R<? extends Integer>) pt;
    }

    void plain(Runnable run, Comparable<String> text, St st, F<?> f, F<? extends Integer> fi, F<T> ft) {
        r = (S<K>) run;
        r = (S<K>) text;
        r = (Text<K>) st;
        r = (Text<?>) st;
        r = (F<T>) f;
        r = (F<? extends Number>) fi;
        r = (F<? extends Number>) ft;
    }

    void variables(K k, V v, T t, U u, L l, List<? extends K> le, List<? super K> ls, List<?> lw) {
        r = (V) k;
        r = (K) u;
        r = (U) k;
        r = (K) le.get(0);
        r = (V) le.get(0);
        r = (K) ls.get(0);
        r = (K) lw.get(0);
        r = (Object) lw.get(0);
        r = (Number) t;
        r = (List<String>) k;
        r = (Comparable<T>) t;
        r = (List<K>) l;
        r = (ArrayList<K>) l;
        r = (List<V>) l;
        r = (Class<K>) k.getClass();
        r = (Class<? extends K>) k.getClass();
        r = (Class<? extends Number>) t.getClass();
        r = (Class<T>) t.getClass();
        r = (K) (r == null ? k : r);
    }

    void raw(List raw, ArrayList array) {
        r = (List<K>) raw;
        r = (List<K>) array;
        r = (ArrayList<K>) raw;
        r = (Collection<? extends K>) raw;
        r = (Set<?>) raw;
    }

    void arrays(K[] ka, U[] ua, List<K>[] lists, P<K[]> pka, P<V[]> pva, Cloneable cloneable) {
        r = (K[]) new Object[0];
        r = (List<K>[]) new List[0];
        r = (List<K>[]) new List<?>[0];
        r = (K[]) ua;
        r = (U[]) ka;
        r = (V[]) ka;
        r = (ArrayList<K>[]) lists;
        r = (Collection<K>[]) lists;
        r = (D<K>) pka;
        r = (D<K>) pva;
        r = (D<? extends K>) pka;
        r = (K[]) cloneable;
        r = (List<K>[]) r;
        r = (T[]) new Number[0];
        r = (K[]) ka.clone();
        r = (U[]) ka.clone();
    }
}
