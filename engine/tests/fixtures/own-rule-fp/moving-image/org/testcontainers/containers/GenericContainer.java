package org.testcontainers.containers;

import org.testcontainers.utility.DockerImageName;

public class GenericContainer<SELF extends GenericContainer<SELF>> {
    public GenericContainer(String image) {}

    public GenericContainer(DockerImageName image) {}
}
