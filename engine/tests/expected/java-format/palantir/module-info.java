/** A module. */
@Deprecated
open module sample.shapes {
    requires transitive java.base;
    requires static java.sql;

    exports sample.shapes to
            other.one,
            other.two;

    opens sample.shapes;

    uses sample.shapes.Service;

    provides sample.shapes.Service with
            sample.shapes.First,
            sample.shapes.Second;
}
