import logging
from dataclasses import dataclass

logger = logging.getLogger(__name__)


@dataclass(frozen=True)
class Failed:
    path: str
    error: OSError


def load(path: str) -> str | Failed:
    try:
        with open(path, encoding="utf-8") as handle:
            return handle.read()
    except OSError as error:
        logger.error("cannot read %s", path, exc_info=error)
        return Failed(path, error)
