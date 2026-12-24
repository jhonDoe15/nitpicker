package org.testcontainers.utility;

public final class DockerImageName {
    public DockerImageName(String name) {}

    public static DockerImageName parse(String name) {
        return new DockerImageName(name);
    }

    public DockerImageName withTag(String tag) {
        return this;
    }

    public DockerImageName asCompatibleSubstituteFor(String other) {
        return this;
    }

    public boolean isCompatibleWith(DockerImageName other) {
        return true;
    }
}
