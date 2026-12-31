package w;

import java.util.List;

public class Uses<U> {
    Open<? super U, ? super U> field;
    Plain<? super U> plain;

    static <A> A first(List<A> all) {
        return all.get(0);
    }

    Open<? super U, ? super U> get() {
        return null;
    }

    void use(Open<? super U, ? super U> open, List<Open<? super U, ? super U>> all) {
        var one = first(all);
        Open<? super U, ? super U> none = null;
        Plain<? super U> other = (Plain<? super U>) null;
        first(List.of(open)).take(null, null);
        new Plain<Plain<? super U>>();
    }
}
