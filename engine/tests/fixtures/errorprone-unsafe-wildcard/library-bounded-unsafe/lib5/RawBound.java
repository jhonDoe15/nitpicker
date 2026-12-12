package lib5;
@SuppressWarnings("rawtypes")
public class RawBound<C extends Enum> { public Obs<? super C> held; public void hold(Obs<? super C> o) {} }
