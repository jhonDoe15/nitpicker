package p;

import java.util.Date;

public class Dto {
    private int x;
    private Date when;

    public void setX(int x) {
        this.x = x;
    }

    public int getX() {
        return x;
    }

    public Date getWhen() {
        return when;
    }

    public static Dto maybe() {
        return null;
    }
}
