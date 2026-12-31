import com.fasterxml.jackson.annotation.JsonTypeInfo;

public class TypedConstants {
    interface Held {
        @JsonTypeInfo(use = JsonTypeInfo.Id.CLASS) Object HELD = new Object();
        @JsonTypeInfo(use = JsonTypeInfo.Id.NAME) Object NAMED = new Object();
    }

    enum Kinds {
        @JsonTypeInfo(use = JsonTypeInfo.Id.CLASS) ONE,
        @JsonTypeInfo(use = JsonTypeInfo.Id.CLASS) TWO { },
        THREE
    }

    @JsonTypeInfo(use = JsonTypeInfo.Id.CLASS, defaultImpl = String.class) Object fallback;
}
