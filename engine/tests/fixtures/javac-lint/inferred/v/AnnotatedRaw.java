package v;

import java.lang.annotation.ElementType;
import java.lang.annotation.Target;

class AnnotatedRaw {
    @Target(ElementType.TYPE_USE)
    @interface Mark {}

    static class Holder {
        static class Box<T> {}
    }

    @SuppressWarnings("rawtypes")
    <T extends Holder.@Mark Box> void fill() {}
}
