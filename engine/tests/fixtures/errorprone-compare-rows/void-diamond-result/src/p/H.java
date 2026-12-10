package p;

public class H {
    public static class Ref<T> {}

    public static class Cb<T> {}

    public interface Translator<T, U> {
        T translate(U response);
    }

    public static class Identity<T> implements Translator<T, T> {
        @Override
        public T translate(T response) {
            return response;
        }
    }

    public <T, U> T go(Cb<T> cb, String path, Object body, Ref<U> ref, Translator<T, U> translator, Object last, Boolean f) {
        return null;
    }

    public <T, U> T go(Cb<T> cb, String path, Ref<U> ref, Translator<T, U> translator, Boolean f) {
        return go(cb, path, null, ref, translator, null, f);
    }

    public <T> T go(Cb<T> cb, String path, Object body, Ref<T> ref, Boolean f) {
        return go(cb, path, ref, new Identity<>(), f);
    }

    public void go(Cb<Void> cb, String path, Object body, Boolean f) {
        go(cb, path, new Ref<>() { }, new Identity<>(), f);
    }

    public void plain(Cb<Void> cb) {
        go(cb, "a", new Ref<Void>(), new Identity<>(), true);
        go(cb, "a", new Ref<>() { }, new Identity<Void>(), true);
    }

    public void text(Cb<String> other) {
        go(other, "a", new Ref<>() { }, new Identity<>(), true);
    }
}
