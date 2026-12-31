package v;

import java.util.ArrayList;
import java.util.List;
import java.util.Optional;

class RawCaptures {
    interface Node<K, V> {
        void init(Context<K, V> context);
    }

    interface Context<K, V> {}

    static class Stub<T> {
        void answer(T value) {}
    }

    static <T> Stub<T> when(T value) {
        return null;
    }

    Node<?, ?> node() {
        return null;
    }

    List<?> list() {
        return null;
    }

    Stub<List<?>> declared;

    void raw(Node<?, ?> source, Context context, Node rawNode, ArrayList rawList, Optional<Node<?, ?>> found) {
        source.init(context);
        when(node()).answer(rawNode);
        when(list()).answer(rawList);
        when(found.get()).answer(rawNode);
        when(source).answer(rawNode);
        declared.answer(rawList);
    }
}
