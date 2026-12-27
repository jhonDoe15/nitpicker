import collections
import json
import os
import re
import subprocess
import sys
import time

config_name, stryker = sys.argv[1], os.path.abspath(sys.argv[2])


def run(label, text):
    name = f'.trial-{label}.mjs'
    open(name, 'w').write(text)
    start = time.time()
    subprocess.run(['node', stryker, 'run', name], check=True, stdout=subprocess.DEVNULL)
    report = json.load(open('reports/quality/mutation/mutation.json'))
    print(label, round(time.time() - start), 's')
    return report


def statuses(report):
    rows = {}
    for path, file in report['files'].items():
        for mutant in file['mutants']:
            start, end = mutant['location']['start'], mutant['location']['end']
            key = (path, start['line'], start['column'], end['line'], end['column'],
                   mutant['mutatorName'], mutant.get('replacement'))
            rows[key] = mutant['status']
    return rows


def findings(rows):
    return {key for key, status in rows.items() if status in ('Survived', 'NoCoverage')}


config = open(config_name).read()
unchecked = re.sub(r'"checkers": \[.*?\]', '"checkers": []', config, flags=re.S)
first = statuses(run('first', unchecked))
ranges = sorted({f'{k[0]}:{k[1]}:{k[2] - 1}-{k[3]}:{k[4] - 1}' for k in findings(first)})
second_config = re.sub(r'"mutate": \[.*?\n  \]', lambda _: '"mutate": ' + json.dumps(ranges), config, flags=re.S)
second = statuses(run('second', second_config))
today = statuses(run('today', config))
print('findings today', len(findings(today)), 'two passes', len(findings(second)),
      'differ', len(findings(today) ^ findings(second)))
print(collections.Counter(today.values()), collections.Counter(second.values()))
