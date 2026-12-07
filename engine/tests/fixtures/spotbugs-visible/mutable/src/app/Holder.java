package app;

import java.util.Date;
import lib.Box;

public class Holder {
    private Box box;
    private Sub sub;
    private Date when;
    private static Box shared = new Box();
    private static Date sharedDate = new Date();

    public Holder(Box box, Sub sub, Date when) {
        this.box = box;
        this.sub = sub;
        this.when = when;
    }

    public Box getBox() {
        return box;
    }

    public Sub getSub() {
        return sub;
    }

    public Date getWhen() {
        return when;
    }

    public static Box shared() {
        return shared;
    }

    public static Date sharedDate() {
        return sharedDate;
    }

    public static void setShared(Box value) {
        shared = value;
    }

    public static void setSharedDate(Date value) {
        sharedDate = value;
    }
}
