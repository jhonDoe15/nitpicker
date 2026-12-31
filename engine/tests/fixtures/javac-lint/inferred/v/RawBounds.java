package v;

class RawBounds {
    static class Loose<E extends Enum> {
        private Class<E> type;

        E read(String name) {
            return (E) Enum.valueOf(this.type, name);
        }
    }

    static class Strict<E extends Enum<E>> {
        private Class<E> type;

        E read(String name) {
            return (E) Enum.valueOf(this.type, name);
        }
    }

    static class Sub implements Comparable {
        static Sub ONE;

        public int compareTo(Object other) {
            return 0;
        }
    }

    static <E extends Comparable<E>> E one(E value) {
        return value;
    }

    void classes() {
        Object erased = (Comparable) one(Sub.ONE);
        Object typed = (Sub) one(Sub.ONE);
    }
}
