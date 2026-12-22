#!/usr/bin/env python3
"""Build database/data/blueprints.json from the game's own DataCore.

The recipe catalogue comes from the Star Citizen Wiki API, which follows a
patch by days or weeks. Until it does, a new patch's blueprint rewards point
at recipes the catalogue does not have. This writes those recipes straight
from the game files, in the shape `starbuddy:sync-blueprints` stores, so
`starbuddy:sync-dcb-blueprints` can add the ones the wiki is missing.

  CraftingBlueprintRecord  libs/foundry/records/crafting/blueprints/crafting/**
                           a recipe: the item it makes (`entityClass`), the
                           craft time, and its slots. The top `mandatoryCost`
                           selects one option per slot; each slot names its
                           material (a resource by SCU or an item by pieces),
                           a minimum quality and the item properties that
                           material's quality moves
  EntityClassDefinition    the item made: name, type, sub type, grade
  ResourceType             resourcetypedatabase.xml: a resource's name
  CraftingGameplayPropertyDef
                           craftedproperties/**: a property's name. Whether
                           higher is better is not in the game data; it is
                           carried over from the wiki's recipes (--labels)
  CraftingGlobalParams     the blueprints every player starts with

The record id is the wiki's uuid, so a recipe added from here is the same row
the wiki sync updates once it has the patch.

Usage (see the extraction notes in the project memory):

    scripts/extract-blueprints.py ~/sc-dcb-xml <global.ini> <patch> [--labels <wiki-rows.json>]

--labels takes the live catalogue as JSON (uuid, type, type_label,
requirement_groups) to reuse the wiki's type labels and `better_when`.
"""
import argparse
import collections
import glob
import json
import os
import re
import sys
import xml.etree.ElementTree as ET
from datetime import date

OUT = os.path.join(os.path.dirname(__file__), '..', 'backend', 'database', 'data', 'blueprints.json')
FILE_REF = re.compile(r'file://[./]*(libs/.*\.xml)$', re.I)


def load_ini(path):
    loc = {}
    for line in open(path, encoding='utf-8-sig', errors='replace'):
        if '=' in line:
            key, _, value = line.partition('=')
            loc[key.strip().split(',', 1)[0].lower()] = value.strip()
    return loc


class Game:
    def __init__(self, root, loc):
        self.root = root
        self.loc = loc
        self.entities = {}
        self.resources = {}
        self.properties = {}
        db = os.path.join(root, 'libs/foundry/records/resourcetypedatabase/resourcetypedatabase.xml')
        for node in ET.parse(db).getroot().iter():
            name = node.findtext('_RecordName_')
            if name and name.startswith('ResourceType.') and node.find('displayName') is not None:
                self.resources[name] = self.text(node.findtext('displayName')) or name.split('.', 1)[1]

    def text(self, key):
        if not key:
            return None
        value = self.loc.get(key.lstrip('@').lower())
        if not value or value.startswith('@') or 'PLACEHOLDER' in value.upper():
            return None
        return value

    def path(self, ref):
        m = FILE_REF.search((ref or '').strip())
        return os.path.join(self.root, m.group(1)) if m else None

    def entity(self, ref):
        path = self.path(ref)
        if not path or not os.path.exists(path):
            return None
        if path not in self.entities:
            tree = ET.parse(path).getroot()
            attach = tree.find('.//AttachDef')
            display = tree.find('.//Localization')
            self.entities[path] = {
                'class': (tree.findtext('_RecordName_') or '').split('.', 1)[-1],
                'uuid': tree.findtext('_RecordId_'),
                'type': attach.findtext('Type') if attach is not None else None,
                'sub_type': attach.findtext('SubType') if attach is not None else None,
                'grade': attach.findtext('Grade') if attach is not None else None,
                'name': self.text(display.findtext('Name')) if display is not None else None,
            }
        return self.entities[path]

    def prop(self, ref):
        path = self.path(ref)
        if not path or not os.path.exists(path):
            return None
        if path not in self.properties:
            tree = ET.parse(path).getroot()
            record = (tree.findtext('_RecordName_') or '').split('.', 1)[-1]
            overrides = []
            for o in tree.iterfind('_RecordValue_/nameOverrides/Item'):
                cond = o.find('condition')
                overrides.append((
                    {i.text for i in cond.iterfind('matchItemTypes/Item')} if cond is not None else set(),
                    {i.text for i in cond.iterfind('matchSubTypes/Item')} if cond is not None else set(),
                    self.text(o.findtext('propertyName')),
                ))
            self.properties[path] = {
                'key': re.sub(r'^gpp_', '', record.lower()),
                'label': self.text(tree.findtext('_RecordValue_/propertyName')),
                'overrides': overrides,
            }
        return self.properties[path]


def num(text):
    """A number as the wiki writes it: 1, not 1.0."""
    value = float(text)
    return int(value) if value.is_integer() else value


def seconds(node):
    if node is None:
        return None
    parts = [int(float(node.findtext(k) or 0)) for k in ('days', 'hours', 'minutes', 'seconds')]
    return ((parts[0] * 24 + parts[1]) * 60 + parts[2]) * 60 + parts[3]


def label(prop, entity):
    """A property's name, as the item made calls it (a mining laser's
    damage is its Laser Power)."""
    for types, sub_types, name in prop['overrides']:
        if name and (not types or entity['type'] in types) and (not sub_types or entity['sub_type'] in sub_types):
            return name
    return prop['label']


def modifiers(game, context, entity, better_when, problems):
    out = []
    for m in context.iter('Item'):
        if m.findtext('_Type_') != 'CraftingGameplayPropertyModifierCommon':
            continue
        prop = game.prop(m.findtext('gameplayPropertyRecord'))
        if prop is None:
            problems['property not found'] += 1
            continue
        ranges = [r for r in (m.find('valueRanges') if m.find('valueRanges') is not None else []) if r.tag == 'Item' and r.find('startQuality') is not None]
        additive = any('IntegerAdditive' in (r.findtext('_Type_') or '') for r in ranges)
        at = ('additiveModifierAtStart', 'additiveModifierAtEnd') if additive else ('modifierAtStart', 'modifierAtEnd')
        segments = [{
            'quality_min': int(float(r.findtext('startQuality'))),
            'quality_max': int(float(r.findtext('endQuality'))),
            'modifier_at_start': num(r.findtext(at[0])),
            'modifier_at_end': num(r.findtext(at[1])),
        } for r in ranges]
        # Like the wiki: a property no material quality moves is 'neutral',
        # and so are power pips, which step in whole numbers rather than
        # scale (CraftModifiers::multiplier skips them).
        if not segments or additive:
            better = 'neutral'
        else:
            better = better_when.get(prop['key'])
            if better is None:
                problems['better_when unknown: ' + prop['key']] += 1
        linear = segments and not additive
        out.append({
            'property_key': prop['key'],
            'label': label(prop, entity),
            'better_when': better,
            # The first range, as the wiki gives it; the rest are segments.
            'quality_range': {'min': segments[0]['quality_min'] if segments else None, 'max': segments[0]['quality_max'] if segments else None},
            'modifier_range': {'at_min_quality': segments[0]['modifier_at_start'] if linear else None, 'at_max_quality': segments[0]['modifier_at_end'] if linear else None},
            'value_range_type': ('linear_integer_additive' if additive else 'linear') if segments else None,
            'value_segments': segments if len(segments) > 1 or additive else None,
        })
    return out


def material(game, option, problems):
    """(name, kind, quantity_mscu, quantity_pieces, min_quality) of a slot's material."""
    kind = option.findtext('_Type_')
    quality = int(float(option.findtext('minQuality') or 0))
    if kind == 'CraftingCost_Resource':
        record = option.find('resource').findtext('_RecordName_')
        scu = float(option.findtext('quantity/standardCargoUnits') or 0)
        return game.resources.get(record, record), 'resource', int(round(scu * 1000)), None, quality
    if kind == 'CraftingCost_Item':
        entity = game.entity(option.findtext('entityClass'))
        if entity is None or not entity['name']:
            problems['item ingredient without a name'] += 1
            return None
        return entity['name'], 'item', None, int(float(option.findtext('quantity') or 1)), quality
    problems['unknown cost ' + str(kind)] += 1
    return None


def blueprint(game, path, defaults, better_when, type_labels, problems):
    tree = ET.parse(path).getroot()
    record = (tree.findtext('_RecordName_') or '').split('.', 1)[-1]
    bp = tree.find('_RecordValue_/blueprint')
    entity = game.entity(bp.findtext('processSpecificData/entityClass'))
    if entity is None:
        problems['no item made'] += 1
        return None
    tiers = [t for t in bp.find('tiers') if t.tag == 'Item']
    if len(tiers) != 1:
        problems[f'{len(tiers)} tiers'] += 1
    costs = tiers[0].find('recipe/costs')
    top = costs.find('mandatoryCost')

    groups, totals = [], collections.OrderedDict()
    for slot in [s for s in top.find('options') if s.tag == 'Item']:
        choices = [o for o in slot.find('options') if o.tag == 'Item'] if slot.find('options') is not None else []
        if len(choices) != 1:
            problems[f'slot with {len(choices)} options'] += 1
        if not choices:
            continue
        got = material(game, choices[0], problems)
        if got is None:
            continue
        name, kind, mscu, pieces, quality = got
        count = int(float(slot.findtext('count') or 1))
        total = totals.setdefault((name, kind), [0, 0])
        total[0] += (mscu or 0) * count
        total[1] += (pieces or 0) * count
        key = slot.findtext('nameInfo/debugName')
        groups.append({
            'key': key,
            'name': game.text(slot.findtext('nameInfo/displayName')) or (key or '').strip(': ').title(),
            'material': name,
            'kind': kind,
            'min_quality': quality,
            'modifiers': modifiers(game, slot.find('context'), entity, better_when, problems),
        })

    type_label = type_labels.get(entity['type'])
    if entity['type'] and type_label is None:
        problems['type label unknown: ' + entity['type']] += 1
        type_label = re.sub(r'(?<=[a-z])(?=[A-Z])', ' ', entity['type'].replace('Char_Armor_', '')).replace('_', ' ')
    grade = entity['grade']
    return {
        'uuid': tree.findtext('_RecordId_'),
        'key': record,
        'name': entity['name'] or entity['class'],
        # The wiki's classes are lowercase.
        'item_class': entity['class'].lower(),
        'item_uuid': entity['uuid'],
        'type': entity['type'],
        'type_label': type_label,
        'sub_type': entity['sub_type'],
        'grade': grade,
        'is_default': os.path.normcase(os.path.realpath(path)) in defaults,
        'craft_time_seconds': seconds(costs.find('craftTime')),
        'tags': [t for t in [type_label, entity['sub_type'], f'Grade {grade}' if grade else None] if t],
        'ingredients': [{
            'name': name,
            'kind': kind,
            'quantity_mscu': mscu or None,
            'quantity_pieces': pieces or None,
        } for (name, kind), (mscu, pieces) in totals.items()],
        'requirement_groups': groups,
    }


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument('root')
    ap.add_argument('ini')
    ap.add_argument('patch')
    ap.add_argument('--labels', help='the live catalogue as JSON, for type labels and better_when')
    args = ap.parse_args()

    game = Game(args.root, load_ini(args.ini))
    better_when, type_labels = {}, {}
    if args.labels:
        for row in json.load(open(args.labels)):
            if row.get('type') and row.get('type_label'):
                type_labels.setdefault(row['type'], row['type_label'])
            for g in (row.get('requirement_groups') or {}).get('groups', []):
                for m in g.get('modifiers', []):
                    # 'neutral' is the wiki's word for a few armor rows; the
                    # rest of the same property says which way is better.
                    if m.get('better_when') and m['better_when'] != 'neutral':
                        better_when.setdefault(m['property_key'], m['better_when'])

    params = os.path.join(args.root, 'libs/foundry/records/crafting/globalparams/craftingglobalparams.xml')
    defaults = {
        os.path.normcase(os.path.realpath(game.path(i.text)))
        for i in ET.parse(params).getroot().iterfind('.//defaultBlueprintSelection/blueprintRecords/Item')
        if game.path(i.text)
    }

    problems = collections.Counter()
    rows = []
    for path in sorted(glob.glob(os.path.join(args.root, 'libs/foundry/records/crafting/blueprints/crafting/**/*.xml'), recursive=True)):
        row = blueprint(game, path, defaults, better_when, type_labels, problems)
        if row:
            rows.append(row)

    out = {
        'patch': args.patch,
        'generated': date.today().isoformat(),
        'source': 'Star Citizen DataCore (Game2.dcb), CraftingBlueprintRecord',
        'blueprints': rows,
    }
    with open(OUT, 'w') as f:
        json.dump(out, f, indent=1, ensure_ascii=False)
        f.write('\n')
    print(f'{len(rows)} blueprints, {sum(r["is_default"] for r in rows)} default', file=sys.stderr)
    for problem, count in problems.most_common():
        print(f'  {count:5}  {problem}', file=sys.stderr)


if __name__ == '__main__':
    main()
