package p;

import java.util.Date;

public class PersonMapperImpl {
    private Date seen;

    public String nameOf(Person person) {
        if (person == null) {
            return null;
        }
        return person.getName();
    }

    public Date getSeen() {
        return seen;
    }

    public static PersonMapperImpl maybe() {
        return null;
    }
}
