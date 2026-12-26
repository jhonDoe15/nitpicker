#!/usr/bin/env python3
"""Groups the `ERROR:` lines of a forbiddenapis run by class, keeps each class's order and orders the classes by name."""
import re
import sys
from collections import defaultdict

blocks = defaultdict(list)
current = []
for line in open(sys.argv[1], encoding='utf-8'):
    line = line.rstrip('\n')
    if not line.startswith('ERROR:'):
        continue
    current.append(line)
    owner = re.match(r'ERROR:\s+in (\S+) ', line)
    if owner:
        blocks[owner.group(1)].append('\n'.join(current))
        current = []
for name in sorted(blocks):
    for block in blocks[name]:
        print(block)
