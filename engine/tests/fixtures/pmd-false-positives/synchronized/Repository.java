public interface Repository {
    void save(long value);

    Config load();
}
