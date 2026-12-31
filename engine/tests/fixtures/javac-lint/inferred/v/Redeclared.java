package v;

class Hidden {
    interface Info {
        <S extends CharSequence> S get(String name);
    }

    interface Context extends Info {
        @Override
        <S extends CharSequence> S get(String name);
    }

    static class Mock implements Context {
        @Override
        public CharSequence get(String name) {
            return null;
        }
    }
}
