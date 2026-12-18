package kiln;

import java.util.Collections;
import java.util.Comparator;
import java.util.List;

public class Spouts {
    interface Sink<A, B> {
        B take(A input);
    }

    static final Sink<String, Integer> LENGTH = new Sink<>() {
        public Integer take(String input) {
            return input.length();
        }
    };

    static final Comparator<String> BY_SIZE = new Comparator<>() {
        public int compare(String left, String right) {
            return left.length() - right.length();
        }
    };

    static Sink<Integer, String> label() {
        return new Sink<>() {
            public String take(Integer input) {
                return "#" + input;
            }
        };
    }

    static int drain(String text) {
        Sink<String, Integer> first = new Sink<>() {
            public Integer take(String input) {
                return input.indexOf(' ');
            }
        };
        return first.take(text);
    }

    static <A> void pour(List<A> inputs, Sink<A, Integer> sink) {
        for (A input : inputs) {
            sink.take(input);
        }
    }

    static void sort(List<String> words) {
        Collections.sort(words, new Comparator<>() {
            public int compare(String left, String right) {
                return left.compareTo(right);
            }
        });
        pour(words, new Sink<>() {
            public Integer take(String input) {
                return input.hashCode();
            }
        });
    }
}
