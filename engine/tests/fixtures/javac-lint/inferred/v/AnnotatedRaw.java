package v;

import java.lang.annotation.ElementType;
import java.lang.annotation.Target;

class AnnotatedRaw {
    @Target(ElementType.TYPE_USE)
    @interface Mark {}

    static class Holder {
        static class Box<T> {
            T value;
        }
    }

    @SuppressWarnings("rawtypes")
    void fill(Holder.@Mark Box box) {
        box.value = "";
    }
}
