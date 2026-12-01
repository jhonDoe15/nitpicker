package p;

import java.io.IOException;
import java.io.ObjectInputStream;
import java.io.Serializable;
import java.util.Date;
import java.util.List;
import java.util.Map;

public class A {
    static class OnThis implements Cloneable {
        public void refresh() {
        }

        public OnThis clone() {
            try {
                OnThis copy = (OnThis) super.clone();
                this.refresh();
                refresh();
                return copy;
            } catch (CloneNotSupportedException e) {
                throw new IllegalStateException(e);
            }
        }
    }

    static class OnCopy implements Cloneable {
        public void refresh() {
        }

        public OnCopy clone() throws CloneNotSupportedException {
            OnCopy copy = (OnCopy) super.clone();
            copy.refresh();
            return copy;
        }
    }

    static class OnCopyTwice implements Cloneable {
        public void refresh() {
        }

        public void other() {
        }

        public OnCopyTwice clone() throws CloneNotSupportedException {
            OnCopyTwice copy = (OnCopyTwice) super.clone();
            copy.refresh();
            copy.refresh();
            copy.other();
            return copy;
        }
    }

    static class Inherited extends OnCopy {
        public Inherited clone() throws CloneNotSupportedException {
            Inherited copy = (Inherited) super.clone();
            copy.refresh();
            return copy;
        }
    }

    static class ViaObject implements Cloneable {
        public void refresh() {
        }

        protected Object clone() throws CloneNotSupportedException {
            Object copy = super.clone();
            ((ViaObject) copy).refresh();
            return copy;
        }
    }

    static class ViaHelper implements Cloneable {
        public void refresh() {
        }

        private void helper(ViaHelper other) {
            other.refresh();
        }

        public ViaHelper clone() throws CloneNotSupportedException {
            ViaHelper copy = (ViaHelper) super.clone();
            helper(copy);
            return copy;
        }
    }

    static class ArgCall implements Cloneable {
        public void refresh(int by) {
        }

        public ArgCall clone() throws CloneNotSupportedException {
            ArgCall copy = (ArgCall) super.clone();
            copy.refresh(1);
            return copy;
        }
    }

    static class SealedCall implements Cloneable {
        public final void refresh() {
        }

        private void quiet() {
        }

        public SealedCall clone() throws CloneNotSupportedException {
            SealedCall copy = (SealedCall) super.clone();
            copy.refresh();
            copy.quiet();
            return copy;
        }
    }

    static class F implements Serializable {
        public void refresh() {
        }

        private void readObject(ObjectInputStream in) throws IOException, ClassNotFoundException {
            in.defaultReadObject();
            refresh();
            refresh();
            System.out.println(toString());
        }
    }

    static class G implements Serializable {
        public void refresh() {
        }

        private void readObject(ObjectInputStream in, int extra) {
            refresh();
        }
    }

    static class H implements Serializable {
        public void refresh() {
        }

        public void count(int by) {
        }

        private void readObject(ObjectInputStream in) throws IOException, ClassNotFoundException {
            H other = new H();
            other.refresh();
            count(1);
            quiet();
        }

        private void quiet() {
            refresh();
        }
    }

    static class I implements Serializable {
        public int count() {
            return 1;
        }

        private void readObject(ObjectInputStream in) throws IOException, ClassNotFoundException {
            if (count() > 1) {
                System.out.println(count());
            }
        }
    }

    static final class J implements Serializable {
        public void refresh() {
        }

        private void readObject(ObjectInputStream in) throws IOException, ClassNotFoundException {
            refresh();
        }
    }

    static class Parent implements Cloneable {
        public void refresh() {
        }

        public Parent clone() throws CloneNotSupportedException {
            return (Parent) super.clone();
        }
    }

    static class NoCast extends Parent {
        public Parent clone() throws CloneNotSupportedException {
            Parent copy = super.clone();
            copy.refresh();
            return copy;
        }
    }

    static class Wide implements Serializable {
        public void merge(String name, int[] parts, List<String> names, Map.Entry<String, Integer> entry, Date when, long[][] grid) {
        }

        public <T> T pick(T first, Object... rest) {
            return first;
        }

        public void refresh() {
        }

        private void readObject(ObjectInputStream in) throws IOException, ClassNotFoundException {
            Wide b = this;
            b.refresh();
            merge("a", null, null, null, null, null);
            System.out.println(pick("x", 1, 2));
        }
    }

    static class Sibling extends Wide {
        private void readObject(ObjectInputStream in) throws IOException, ClassNotFoundException {
            Wide other = new Wide();
            other.refresh();
            super.refresh();
            Object.class.hashCode();
        }
    }

    static class Library implements Serializable {
        List<String> names = new java.util.ArrayList<>();

        private void readObject(ObjectInputStream in) throws IOException, ClassNotFoundException {
            names.add("x");
            System.out.println(names.size());
            int n = in.readInt();
            System.out.println(new StringBuilder().append(n).toString());
        }
    }
}
