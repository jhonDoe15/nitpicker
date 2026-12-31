package p;

class Setters<T> {
    static <T> Setters<T> setHidden() { return null; }
    Setters<T> setOwn() { return null; }
    static <U> Setters<U> setOther() { return null; }
    <U extends Boolean> void bounded(U one) { U isBounded = one; Boolean isBoxed = null; }

    class Inner {
        Setters.Inner setRaw() { return null; }
        Setters<T>.Inner setWritten() { return null; }
        Inner setShort() { return null; }
        Setters<String>.Inner setAnother() { return null; }

        class Deep {
            Deep setA() { return null; }
            Inner.Deep setB() { return null; }
            Setters<T>.Inner.Deep setC() { return null; }
        }
    }
}
