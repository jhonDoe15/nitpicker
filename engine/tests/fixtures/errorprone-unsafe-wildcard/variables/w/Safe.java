package w;

import java.util.List;

public class Safe<N extends Number, I extends Integer> {
    Sink<? super N> number;
    Sink<? super I> integer;

    static <A> A first(List<A> all) {
        return all.get(0);
    }

    String color = "\u001B[31m";

    void use(List<Sink<? super N>> all) {
        var one = first(all);
        Sink<? super N> none = null;
        first(all).take(null);
    }
}
