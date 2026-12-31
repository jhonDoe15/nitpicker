package v;

import java.util.Collection;
import java.util.List;
import java.util.function.Consumer;

class Tokens {
    interface Customizer<T> {}

    static class Callbacks<C> {
        void invoke(Consumer<C> invoker) {}
    }

    static <C, A> Callbacks<C> callbacks(Class<C> type, Collection<? extends C> found, A argument) {
        return new Callbacks<>();
    }

    void tokens(List<Customizer<String>> typed, Object factory) {
        callbacks(Customizer.class, typed, factory).invoke(customizer -> {});
        callbacks(Consumer.class, List.of(), factory).invoke(consumer -> {});
    }
}
