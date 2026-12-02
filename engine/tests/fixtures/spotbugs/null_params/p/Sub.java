package p;
public class Sub extends Sink {
    @Override public void over(Object o) { }
    public void viaSuper() { super.free(null); }
    public void viaSuperFinal() { super.fin(null); }
    public Sub() { super(null); }
}
