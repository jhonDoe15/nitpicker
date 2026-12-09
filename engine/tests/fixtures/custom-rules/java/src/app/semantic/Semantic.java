package app.semantic;

import java.util.ArrayList;
import java.util.HashSet;
import java.util.LinkedList;
import org.springframework.transaction.annotation.Transactional;

class Date {}

class Semantic {
    Object dates() {
        Object real = new java.util.Date();
        Object local = new Date();
        return real == local ? new ArrayList<String>() : new LinkedList<String>();
    }

    Object set() {
        return new HashSet<String>();
    }

    @Transactional
    private void saved() {}

    @other.Transactional
    private void lookAlike() {}

    @Transactional
    public void open() {}
}
