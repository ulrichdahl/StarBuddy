#!/usr/bin/env python3
"""Build database/data/blueprint-pools.json from the game's own DataCore.

Blueprints are not bought: with eight exceptions every recipe in the game is
handed out by a mission, and the game decides which one from a weighted pool.
Three record types carry that, and the join between them is what this script
writes out:

  BlueprintPoolRecord   libs/foundry/records/crafting/blueprintrewards/**
                        a pool: `blueprintRewards`, each a blueprint record
                        path and a `weight`
  ContractGenerator     libs/foundry/records/contracts/contractgenerator/**
                        the repeatable career missions. A contract's
                        `contractResults` may hold a `BlueprintRewards` entry
                        naming a pool and a `chance`
  ScenarioProgress      libs/foundry/records/contracts/contractscenarios/**
                        limited-time events. `tierRewards` award pools at a
                        `minPoints` threshold

A contract (or the generator holding it) can be marked `notForRelease` or
`workInProgress`, which is the game saying the mission is written but not live.
Those are carried through: a pool whose every mission is flagged has no way of
being earned at all, however good its contents look.

Mission titles and contractor names are localization keys resolved against
global.ini.

Each mission also says what it asks of the player and where it is offered,
both set per contract rather than per pool:

  minStanding           the lowest reputation rank the contract is offered
                        at (on the contract, or in a Reputation prerequisite),
                        named by the contractor's own ladder (Applicant…)
  Locality              ContractPrerequisite_Locality on the contract or its
                        sub-contracts: a MissionLocality record listing a
                        planet with its moons and Lagrange points, or a Pyro
                        region of planets. Only the planets are kept; a
                        mission offered on every planet of a system is named
                        by the system.
  Location              ContractPrerequisite_Location: one starmap object,
                        a planet, moon, outpost, rest stop, station or a whole
                        system. Moons, outposts and rest stops count for their
                        planet; Nyx's stations and Levski for Nyx itself.

And what a mission pays in reputation, from the success results of the
contract (ContractResult_LegacyReputation, whose reward record holds the
amount): the contractor's own ladder and, apart, the guild's.

Usage (see the extraction notes in the project memory):

    unp4k extract "<Data.p4k>" "*.dcb" -o /tmp/dcb
    starbreaker dcb extract --dcb "/tmp/dcb/Data\\Game2.dcb" -o ~/sc-dcb-xml --format xml
    ~/Games/star-citizen/extract-global-ini.sh          # or use an existing global-*.ini
    scripts/extract-blueprint-pools.py ~/sc-dcb-xml <global.ini> <patch>
"""
import collections
import glob
import json
import os
import re
import sys
import xml.etree.ElementTree as ET
from datetime import date

OUT = os.path.join(os.path.dirname(__file__), '..', 'backend', 'database', 'data', 'blueprint-pools.json')

# A title is written for the mobiGlas, which substitutes the target and place
# at generation time. Nothing here can, so the hole reads as one.
PLACEHOLDER = re.compile(r'~mission\([^)]*\)')
MARKUP = re.compile(r'</?EM\d*>')


def load_ini(path):
    loc = {}
    for line in open(path, encoding='utf-8-sig', errors='replace'):
        if '=' in line:
            key, _, value = line.partition('=')
            loc[key.strip().lower()] = value.strip()
    return loc


def clean(text):
    if not text:
        return None
    text = MARKUP.sub('', PLACEHOLDER.sub('…', text)).strip()
    return text or None


def params(node):
    """The `param`/`value` pairs of a ContractParamOverrides block."""
    out = {}
    if node is None:
        return out
    for item in node.iter('Item'):
        key, value = item.findtext('param'), item.findtext('value')
        if key and key not in out:
            out[key] = value
    return out


def read_pools(root):
    pools = {}
    for path in glob.glob(root + '/libs/foundry/records/crafting/blueprintrewards/**/*.xml', recursive=True):
        tree = ET.parse(path)
        record = tree.getroot().findtext('_RecordName_') or ''
        if not record.startswith('BlueprintPoolRecord.'):
            continue
        rewards = []
        for item in tree.iter('Item'):
            if item.findtext('_Type_') != 'BlueprintReward':
                continue
            key = os.path.basename(item.findtext('blueprintRecord') or '').rsplit('.', 1)[0]
            if key:
                rewards.append({'key': key, 'weight': float(item.findtext('weight') or 0)})
        pools[os.path.basename(path).rsplit('.', 1)[0]] = {'record': record, 'blueprints': rewards}
    return pools


def flagged(node, name):
    return node is not None and (node.findtext(name) or '').strip() == 'true'


def base(path):
    return os.path.basename(path or '').rsplit('.', 1)[0]


# A planet's own starmap object: `.../system/stanton/stanton1/starmapobject.stanton1.xml`
# or `.../system/pyro/pyro1/pyro1.xml`. Moons end in a letter, stars in "star".
PLANET = re.compile(r'/system/(\w+)/(\w+\d)/(?:starmapobject\.)?\2\.xml')
SYSTEM_NAMES = {'stanton': 'Stanton', 'pyro': 'Pyro', 'nyx': 'Nyx'}
# The objects that stand for a whole system: its star, its solar-system
# record, or the bare `pu/nyx.xml`.
WHOLE_SYSTEM = re.compile(r'/(?:system/(\w+)/\1star/(?:starmapobject\.)?\1star|(\w+)solarsystem|pu/(stanton|pyro|nyx))\.xml$')
# Places that belong to one planet: a moon (`stanton1a`), an outpost
# (`pyro5a_outpost_…`), a rest stop (`rr_p3_l1` is Pyro III's), the prison mine.
ON_PLANET = re.compile(r'/system/\w+/(\w+\d)[a-z]/|/pu/(pyro\d)[a-z]?_outpost|/reststop/rr_p(\d)_|/prisonmine_(stanton\d)')


def planets_at(path, systems, near=True):
    """A starmap object → the planets it stands for: itself, its planet, or
    every planet of its system. Nothing for a jump point or the like.

    `near` also counts a moon, outpost or rest stop for its planet. Right for
    a contract naming that one place, wrong inside a locality list: Pyro's
    region B is Bloom plus a rest stop at a Lagrange point of Pyro V, which
    does not put Pyro V in it."""
    path = (path or '').replace(os.sep, '/').lower()
    m = PLANET.search(path)
    if m:
        return [m.group(2)]
    m = WHOLE_SYSTEM.search(path)
    if m:
        return sorted(systems.get(next(g for g in m.groups() if g), ()))
    if not near:
        return []
    m = ON_PLANET.search(path)
    if m:
        moon, outpost, reststop, mine = m.groups()
        return [moon or outpost or mine or f'pyro{reststop}']
    # Nyx's planets have no stations of their own: Levski and the Keeger
    # and Glaciem bases are Nyx's.
    if '/system/nyx/' in path or '_nyx_' in path:
        return sorted(systems.get('nyx', ()))
    return []


def read_places(root, loc):
    """MissionLocality record → the planets it offers missions on, and each
    system's planets, so a mission on all of them can name the system."""
    localities, systems = {}, collections.defaultdict(set)
    for path in glob.glob(root + '/libs/foundry/records/starmap/pu/system/*/*/*.xml'):
        m = PLANET.search(path.replace(os.sep, '/'))
        if m:
            systems[m.group(1)].add(m.group(2))
    for path in glob.glob(root + '/libs/foundry/records/missiondata/pu_missionlocality/**/*.xml', recursive=True):
        planets = []
        for item in ET.parse(path).iter('Item'):
            for planet in planets_at(item.text, systems, near=False):
                if planet not in planets:
                    planets.append(planet)
        localities[base(path)] = planets
    return localities, systems


def read_rep_rewards(root):
    """Reputation reward record → the amount it grants."""
    out = {}
    for path in glob.glob(root + '/libs/foundry/records/reputation/rewards/**/*.xml', recursive=True):
        amount = ET.parse(path).getroot().findtext('.//reputationAmount')
        if amount:
            out[base(path).lower()] = int(float(amount))
    return out


def pays(contract, rewards):
    """What finishing a contract pays in reputation: (contractor, guild).
    A result counts when its first missionResults flag, success, is set."""
    rep, guild = [], []
    for item in contract.iter('Item') if contract is not None else ():
        if item.findtext('_Type_') != 'ContractResult_LegacyReputation':
            continue
        flags = item.find('missionResults')
        if flags is None or not len(flags) or flags[0].text != 'true':
            continue
        amount = rewards.get(base(item.findtext('.//reward')).lower())
        if not amount:
            continue
        scope = base(item.findtext('.//reputationScope')).lower()
        (guild if scope == 'reputationscope_guild' else rep).append(amount)
    return (max(rep) if rep else None), (max(guild) if guild else None)


def read_standings(root, loc):
    """Reputation standing record → (rank number, the rank's name)."""
    out = {}
    for path in glob.glob(root + '/libs/foundry/records/reputation/standings/**/*.xml', recursive=True):
        m = re.search(r'rank(\d+)$', base(path), re.I)
        if not m:
            continue
        name = loc.get((ET.parse(path).getroot().findtext('.//displayName') or '').lstrip('@').lower())
        out[base(path).lower()] = (int(m.group(1)), clean(name))
    return out


def asks(contract, generator, standings):
    """The lowest rank a contract is offered at, and the localities it is offered in."""
    ranks, places = [], []
    if contract is not None:
        direct = contract.find('minStanding')
        if direct is not None and base(direct.text).lower() in standings:
            ranks.append(standings[base(direct.text).lower()])
    # The contract's own say first; the generator's defaults only for what
    # the contract leaves open.
    for node in (contract, generator.find('defaultAvailability') if generator is not None else None):
        if node is None:
            continue
        found_ranks, found_places = [], []
        for item in node.iter('Item'):
            kind = item.findtext('_Type_') or ''
            if kind == 'ContractPrerequisite_Reputation' and item.findtext('exclude') != 'true':
                rank = standings.get(base(item.findtext('minStanding')).lower())
                if rank:
                    found_ranks.append(rank)
            elif kind == 'ContractPrerequisite_Locality':
                place = base(item.findtext('localityAvailable'))
                if place:
                    found_places.append(place)
            elif kind == 'ContractPrerequisite_Location' and item.findtext('locationAvailable'):
                # One starmap object rather than a locality record: kept as
                # its path, told apart by the leading @.
                found_places.append('@' + item.findtext('locationAvailable'))
        ranks = ranks or found_ranks
        places = places or found_places
    return (min(ranks) if ranks else None), places


def read_contracts(root, loc, standings, rewards):
    """Every (pool, contractor, mission title) a contract generator awards."""
    hits = []
    for path in glob.glob(root + '/libs/foundry/records/contracts/**/*.xml', recursive=True):
        if 'blueprintPool' not in open(path, encoding='utf-8', errors='replace').read():
            continue
        tree = ET.parse(path)
        parents = {child: parent for parent in tree.iter() for child in parent}
        for node in tree.iter():
            if node.findtext('_Type_') != 'BlueprintRewards':
                continue
            # Walk out to the contract this result belongs to, and on to the
            # generator, which is where the contractor's name is set.
            cur, contract, generator = node, None, None
            while cur is not None:
                kind = cur.findtext('_Type_') or ''
                if contract is None and 'Contract' in kind and kind not in ('ContractResults', 'ContractGenerator') and 'Handler' not in kind:
                    contract = cur
                if 'Handler' in kind or kind == 'ContractGenerator':
                    generator = cur
                    break
                cur = parents.get(cur)
            over = params(contract.find('paramOverrides')) if contract is not None else {}
            gen = params(generator.find('contractParams')) if generator is not None else {}
            resolve = lambda key: loc.get((key or '').lstrip('@').lower())
            rank, places = asks(contract, generator, standings)
            rep, guild = pays(contract, rewards)
            hits.append({
                'pool': os.path.basename(node.findtext('blueprintPool') or '').rsplit('.', 1)[0],
                'chance': float(node.findtext('chance') or 0),
                'contractor': clean(resolve(gen.get('Contractor')) or resolve(over.get('Contractor'))),
                'mission': clean(resolve(over.get('Title'))),
                # Written but not live. Either flag, on the contract or on the
                # generator that holds it, takes the mission off the board.
                'unreleased': any(flagged(n, f) for n in (contract, generator)
                                  for f in ('notForRelease', 'workInProgress')),
                'rank': rank,
                'localities': places,
                'rep': rep,
                'guild': guild,
            })
    return hits


def read_scenarios(root):
    """Event progression tiers, which award pools at a points threshold."""
    tiers = []
    for path in glob.glob(root + '/libs/foundry/records/contracts/contractscenarios/*.xml', recursive=True):
        if 'blueprintPool' not in open(path, encoding='utf-8', errors='replace').read():
            continue
        tree = ET.parse(path)
        record = tree.getroot().findtext('_RecordName_') or ''
        event = record.split('.')[-1].replace('_ScenarioProgress', '')
        for node in tree.iter():
            if node.findtext('_Type_') != 'STierReward':
                continue
            listed = node.find('blueprintPool')
            for item in listed if listed is not None else []:
                tiers.append({
                    'pool': os.path.basename(item.text or '').rsplit('.', 1)[0],
                    'event': event,
                    'min_points': int(float(node.findtext('minPoints') or 0)),
                })
    return tiers


def main():
    root, ini, patch = sys.argv[1], sys.argv[2], sys.argv[3]
    loc = load_ini(ini)
    pools = read_pools(root)
    localities, systems = read_places(root, loc)
    hits = read_contracts(root, loc, read_standings(root, loc), read_rep_rewards(root))

    def planets_of(place):
        return planets_at(place[1:], systems) if place.startswith('@') else localities.get(place, [])

    def where(hits_of_title):
        """The planets a title is offered on, a whole system named once."""
        planets = {p for h in hits_of_title for l in h['localities'] for p in planets_of(l)}
        names = []
        for system, all_planets in sorted(systems.items()):
            mine = sorted(p for p in planets if p in all_planets)
            if not mine:
                continue
            if set(mine) == all_planets:
                names.append(SYSTEM_NAMES.get(system, system.title()))
            else:
                names.extend(clean(loc.get(p.lower())) or p for p in mine)
        return names
    tiers = read_scenarios(root)

    by_pool = collections.defaultdict(list)
    for hit in hits:
        by_pool[hit['pool']].append(hit)
    events = collections.defaultdict(list)
    for tier in tiers:
        events[tier['pool']].append(tier)

    out = []
    for key, pool in sorted(pools.items()):
        sources = []
        # One source per contractor: a pool is usually reachable from a dozen
        # missions of theirs, and the player picks the one they like.
        for contractor, group in sorted(collections.Counter(h['contractor'] for h in by_pool[key]).items(), key=lambda kv: -kv[1]):
            theirs = [h for h in by_pool[key] if h['contractor'] == contractor]
            # A title the game has more than one contract for is live if any
            # of them is, and an unnamed mission still says whether it is.
            missions = {}
            by_title = collections.defaultdict(list)
            for hit in theirs:
                title = hit['mission']
                missions[title] = missions.get(title, True) and hit['unreleased']
                by_title[title].append(hit)

            def mission(title, flag):
                # A title the game has several contracts for (per rank, per
                # region) asks the lowest of their ranks and is offered
                # wherever any of them is. Only the live contracts count
                # when there are any.
                these = [h for h in by_title[title] if flag or not h['unreleased']]
                ranks = [h['rank'] for h in these if h['rank']]
                low = min(ranks) if ranks else None

                def span(field):
                    # The contracts of one title can pay differently (per rank).
                    amounts = [h[field] for h in these if h[field]]
                    return [min(amounts), max(amounts)] if amounts else None
                return {'title': title, 'unreleased': flag,
                        'min_rank': low[0] if low else None, 'rank': low[1] if low else None,
                        'planets': where(these), 'rep': span('rep'), 'guild_rep': span('guild')}

            sources.append({
                'kind': 'contract',
                'contractor': contractor,
                'chance': max(h['chance'] for h in theirs),
                'missions': [mission(title, flag)
                             for title, flag in sorted(missions.items(), key=lambda kv: (kv[0] is None, kv[0] or ''))],
            })
        for tier in sorted(events[key], key=lambda t: t['min_points']):
            sources.append({'kind': 'event', 'event': tier['event'], 'min_points': tier['min_points']})
        # Whether anything on the board can hand this pool out today.
        awardable = any(
            source['kind'] == 'event' or any(not m['unreleased'] for m in source['missions'])
            for source in sources
        )
        out.append({
            'key': key,
            'record': pool['record'],
            'awardable': awardable,
            'blueprints': pool['blueprints'],
            'sources': sources,
        })

    payload = {
        '_meta': {
            'patch': patch,
            'updated': date.today().isoformat(),
            'source': 'Data.p4k > Game2.dcb > BlueprintPoolRecord + ContractGenerator + ScenarioProgress, '
                      'mission titles and contractors resolved against global.ini',
            'notes': 'Regenerate with scripts/extract-blueprint-pools.py after a game patch, then run '
                     'php artisan starbuddy:sync-blueprint-pools.',
            'generator': 'scripts/extract-blueprint-pools.py',
        },
        'pools': out,
    }
    with open(os.path.abspath(OUT), 'w', encoding='utf-8') as fh:
        json.dump(payload, fh, ensure_ascii=False, indent=1)
        fh.write('\n')

    awarded = [p for p in out if p['sources']]
    live = [p for p in awarded if p['awardable']]
    print(f"{len(out)} pools, {len(awarded)} awarded by something, {len(live)} of those live now, "
          f"{len({b['key'] for p in out for b in p['blueprints']})} distinct blueprints")
    print(f"wrote {os.path.abspath(OUT)}")


if __name__ == '__main__':
    main()
