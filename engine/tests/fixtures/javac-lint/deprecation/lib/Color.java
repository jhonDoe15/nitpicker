package lib;

public enum Color {
    RED,
    @Deprecated
    GREEN,
    @Deprecated(forRemoval = true)
    BLUE
}
