package v;

import java.util.List;

class Overrides {
    interface Query<T> {
        <S extends T> List<S> find(Class<S> type);

        <S> S first(S value);
    }

    interface Cities extends Query<CharSequence> {
        List<String> find(String name);

        @Override
        <S> S first(S value);
    }

    static class Task {
        void setSize(int size) {}
    }

    <T extends Task> void configure(T task, List<Integer> sizes) {
        sizes.forEach(task::setSize);
    }
}
