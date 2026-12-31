package p;

public enum Kind {
    ONE;

    private void readObject(Object in) {
        in.hashCode();
        in.hashCode();
        in.hashCode();
        in.hashCode();
    }
}
