package app;
public class Single extends lib.CloneBase { private static final Single INSTANCE = new Single(); private Single() { } public static Single getInstance() { return INSTANCE; } }
