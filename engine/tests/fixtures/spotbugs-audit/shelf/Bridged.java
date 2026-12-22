package shelf;

import java.util.ArrayList;
import java.util.List;

public class Bridged {
    public ArrayList<String> names() {
        return new ArrayList<>();
    }

    List<String> read() {
        return names();
    }
}
