#!/usr/bin/env python3
"""Mission cooldowns from the game files, for the client's cooldown timers.

    python3 scripts/extract-mission-cooldowns.py <xml root> <global.ini> <patch>

writes client/src-tauri/gamedata/mission-cooldowns.json: every contract title
the game holds back from a player for a while after they finish it.

Where it comes from: each contract handler in
libs/foundry/records/contracts/contractgenerator/** has a
defaultAvailability with hasPersonalCooldown, personalCooldownTime and
personalCooldownTimeVariation, in minutes, counted from when the contract
ends complete. That handler's contracts all share it; no contract overrides
it. Logs from 5.0 agree: a 45 ± 10 minute contract was taken again 51.9
minutes after it was finished, and never sooner than 35.

A title can hold a ~mission(...) placeholder, filled in by the game (a
target's name, a place). Those are written with "…", which the client
matches as a wildcard. One title on several handlers gets the shortest
`min` and the longest `max` of them, so "ready" is never said too soon. A
title on one handler with a cooldown and another without counts as having
one: the log does not say which handler a contract came from. Cooldowns
under five minutes are left out.
"""

import collections
import glob
import importlib.util
import json
import os
import sys
import xml.etree.ElementTree as ET

HERE = os.path.dirname(os.path.abspath(__file__))
OUT = os.path.join(HERE, '..', 'client', 'src-tauri', 'gamedata', 'mission-cooldowns.json')

# The pool extractor already reads global.ini, contract params and titles.
_spec = importlib.util.spec_from_file_location('pools', os.path.join(HERE, 'extract-blueprint-pools.py'))
pools = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(pools)


def cooldown(availability):
    """(min, max) minutes, or None for no personal cooldown."""
    if availability.findtext('hasPersonalCooldown') != 'true':
        return None
    base = float(availability.findtext('personalCooldownTime') or 0)
    spread = float(availability.findtext('personalCooldownTimeVariation') or 0)
    # A minute or two is a placeholder, not a wait worth a timer.
    if base < 5:
        return None
    return max(0.0, base - spread), base + spread


def main():
    root, ini, patch = sys.argv[1], sys.argv[2], sys.argv[3]
    loc = pools.load_ini(ini)
    found = collections.defaultdict(list)
    for path in glob.glob(root + '/libs/foundry/records/contracts/contractgenerator/**/*.xml', recursive=True):
        for handler in ET.parse(path).iter():
            availability = handler.find('defaultAvailability')
            if availability is None:
                continue
            cd = cooldown(availability)
            if cd is None:
                continue
            for contract in handler.iter():
                over = contract.find('paramOverrides')
                if over is None:
                    continue
                key = (pools.params(over).get('Title') or '').lstrip('@').lower()
                title = pools.clean(loc.get(key))
                # Unwritten titles and ones that are nothing but placeholders
                # would match every mission.
                if not title or 'UNINITIALIZED' in title or not title.replace('…', '').strip():
                    continue
                found[title].append(cd)

    missions = [
        {'title': t, 'min': min(lo for lo, _ in cds), 'max': max(hi for _, hi in cds)}
        for t, cds in found.items()
    ]
    # Most written words first: the client takes the first that matches, so
    # "Verified Bounty: … at QV Breaker Station" wins over "Verified Bounty: … at …".
    missions.sort(key=lambda m: (-len(m['title'].replace('…', '')), m['title']))
    with open(OUT, 'w', encoding='utf-8') as f:
        json.dump({'patch': patch, 'source': 'contractgenerator defaultAvailability, minutes from completion',
                   'missions': missions}, f, ensure_ascii=False, indent=1)
        f.write('\n')
    print(f'{len(missions)} titles with a cooldown -> {os.path.relpath(OUT)}')


if __name__ == '__main__':
    main()
