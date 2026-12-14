package javax.jdo;

public interface Query {
    void setFilter(String filter);

    void setGrouping(String grouping);

    void setOrdering(String ordering);
}
