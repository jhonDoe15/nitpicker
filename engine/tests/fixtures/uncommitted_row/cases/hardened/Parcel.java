package shop;

import jakarta.persistence.Entity;
import jakarta.persistence.PrePersist;
import java.util.UUID;
import lib.Numbered;

/** Its id and the setter of it come from a class outside the build. */
@Entity
class Parcel extends Numbered {}

/** The insert gives the id, which has its annotation on the getter. */
@Entity
class Ticket {
    String code;

    @jakarta.persistence.Id
    public String getCode() {
        return code;
    }

    @PrePersist
    void number() {
        code = UUID.randomUUID().toString();
    }

    static Ticket coded(String code) {
        Ticket ticket = new Ticket();
        ticket.code = code;
        return ticket;
    }
}

/** A primitive id is zero until the insert, and methods that call themselves change the state. */
@Entity
class Invoice {
    @jakarta.persistence.Id @jakarta.persistence.GeneratedValue
    private long id = 0;

    private int state;
    private int total;

    long getId() {
        return id;
    }

    void init(int count) {
        change(count);
        init(count - 1);
        init(count - 2);
    }

    void change(int next) {
        if (state != next) {
            state = next;
            refresh();
        }
    }

    private void refresh() {
        if (total > 10) {
            change(2);
        } else if (total > 5) {
            change(1);
        } else {
            change(0);
        }
    }
}
