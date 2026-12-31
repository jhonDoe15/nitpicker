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
}
