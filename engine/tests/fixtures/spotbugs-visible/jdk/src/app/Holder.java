package app;

import lib.Box;
import org.w3c.dom.Document;

public class Holder {
    private Document doc;
    private Box box;

    public Holder(Document doc, Box box) {
        this.doc = doc;
        this.box = box;
    }

    public Document getDoc() {
        return doc;
    }

    public Box getBox() {
        return box;
    }
}
