package s;
import java.net.*;

public class S5 {
    enum E {
        A {
            {
                new Socket();
            }
        },
        B
    }
}
