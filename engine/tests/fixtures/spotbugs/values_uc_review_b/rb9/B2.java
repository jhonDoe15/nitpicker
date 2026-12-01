package rb9;
public class B2 {
    int f;
    void g() {
        if (f > 3) { return; }
        new B3(this);
        if (f > 3) { System.out.println("z"); }
    }
}
