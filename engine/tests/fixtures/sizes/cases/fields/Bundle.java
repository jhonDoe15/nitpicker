package cases.fields;

import java.util.ArrayList;
import java.util.List;

public final class Bundle {
    private final List<String> names;
    private final List<String> emptied;
    private final List<String> fixed;

    private Bundle(List<String> names, List<String> emptied, List<String> fixed) {
        this.names = names;
        this.emptied = emptied;
        this.fixed = fixed;
    }

    private static List<String> noNames() {
        return new ArrayList<>();
    }

    public static Builder builder() {
        return new Builder();
    }

    public List<String> names() {
        return names;
    }

    public List<String> emptied() {
        return emptied;
    }

    public List<String> fixed() {
        return fixed;
    }

    public void trim() {
        emptied.removeIf(name -> name.length() > 3);
    }

    public static final class Builder {
        private List<String> names;
        private boolean named;
        private List<String> emptied;
        private List<String> fixed;

        Builder() {
        }

        public Builder names(List<String> wanted) {
            names = wanted;
            named = true;
            return this;
        }

        public Builder emptied(List<String> wanted) {
            emptied = wanted;
            return this;
        }

        public Builder fixed(List<String> wanted) {
            fixed = wanted;
            return this;
        }

        public Bundle build() {
            List<String> chosen = names;
            if (!named) {
                chosen = Bundle.noNames();
            }
            return new Bundle(chosen, emptied, fixed);
        }
    }
}
