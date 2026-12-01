package p;

import java.io.IOException;
import java.io.ObjectInputStream;
import java.io.Serializable;

public class A implements Cloneable, Serializable {
    private int size;

    public A() {
        setup();
    }

    public A(int size) {
        this.size = size;
        again();
    }

    public A(String s) {
        locked();
    }

    private void setup() {
        deeper();
    }

    private void deeper() {
        refresh();
    }

    private void again() {
        refresh();
        again2();
    }

    private void again2() {
        again();
    }

    private final void locked() {
        refresh();
    }

    public void refresh() {
        size++;
    }

    @Override
    public A clone() {
        try {
            A copy = (A) super.clone();
            copy.refresh();
            refresh();
            return copy;
        } catch (CloneNotSupportedException e) {
            throw new IllegalStateException(e);
        }
    }

    private void readObject(ObjectInputStream in) throws IOException, ClassNotFoundException {
        in.defaultReadObject();
        this.refresh();
        late();
    }

    private void late() {
        refresh();
    }
}
