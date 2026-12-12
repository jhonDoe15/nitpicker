import logging

logger = logging.getLogger(__name__)


class LoadError(Exception):
    pass


def load(path: str) -> str:
    try:
        with open(path, encoding="utf-8") as handle:
            return handle.read()
    except OSError as error:
        logger.exception("cannot read %s", path)
        raise LoadError(path) from error


def parse(text: str) -> int:
    try:
        return int(text)
    except ValueError:
        logger.exception("cannot parse %s", text)
        raise


def size(path: str) -> int:
    try:
        with open(path, encoding="utf-8") as handle:
            return len(handle.read())
    except OSError as error:
        logger.error("cannot read %s: %s", path, error)
        raise LoadError(path, error)
