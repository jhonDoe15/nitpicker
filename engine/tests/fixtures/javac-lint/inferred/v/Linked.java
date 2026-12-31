package v;

import java.util.ArrayList;
import java.util.List;

class Linked<E> {
    static <Z> void many(Z... values) {}

    static <T, U extends T> U pick(T value) {
        return null;
    }

    <U extends E> U sub() {
        return null;
    }

    void locals() {
        var one = pick(new ArrayList<String>());
        many(one);
    }

    void casts() {
        Object two = (List<String>) pick(new ArrayList<String>());
        Object three = (E) sub();
    }
}
