package v;

import java.lang.annotation.ElementType;
import java.lang.annotation.Target;
import java.util.List;

class Annotated {
    @Target(ElementType.TYPE_USE)
    @interface Mark {}

    static class Outer {
        @Deprecated
        static class Old {}

        static class Plain {
            List<String> names;

            @Deprecated
            void gone() {}
        }
    }

    Outer.@Mark Plain plain;

    void use(Outer.@Mark Plain given) {
        given.gone();
        plain.gone();
        String first = plain.names.get(0);
    }

    Object make() {
        return (Outer.@Mark Old) null;
    }
}
