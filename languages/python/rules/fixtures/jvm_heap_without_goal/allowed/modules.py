import subprocess

DEADLINE_SECONDS = 600


def build_modules(modules: list[str], share: int) -> None:
    for module in modules:
        subprocess.run(
            [
                "java",
                f"-XX:MaxRAMPercentage={share}",
                "-XX:GCTimeRatio=4",
                "-cp",
                "lib",
                "Main",
                module,
            ],
            timeout=DEADLINE_SECONDS,
            check=True,
        )
