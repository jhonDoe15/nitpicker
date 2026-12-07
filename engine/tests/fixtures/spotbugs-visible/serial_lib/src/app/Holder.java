package app;
public class Holder implements java.io.Serializable { private static final long serialVersionUID = 1L; private lib.Thing thing; private lib.Shape shape; private Thread control; public Holder(lib.Thing t, lib.Shape s, Thread c) { thing = t; shape = s; control = c; } public Object[] parts() { return new Object[] {thing, shape, control}; } }
