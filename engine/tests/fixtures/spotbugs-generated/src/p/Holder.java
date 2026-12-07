package p;

public class Holder {
    String name;
    int count;
    private String label;

    public int length() {
        return name.length();
    }

    public void bump() {
        count = 3;
    }

    public String label() {
        return label;
    }

    public void dead() {
        int x = 5;
        x = 6;
    }

    public boolean same(String other) {
        return other == "a";
    }
}
