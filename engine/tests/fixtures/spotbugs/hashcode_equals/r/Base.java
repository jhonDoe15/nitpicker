package r;

public abstract class Base {
    int a;

    public boolean equals(Object o) {
        return o instanceof Base && ((Base) o).a == a;
    }
}
