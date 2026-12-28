import type { Beacon } from './types'

/** What an export file says it is; the import endpoint checks the same. */
export const BEACON_FILE_FORMAT = 'starbuddy-beacons'
export const BEACON_FILE_VERSION = 1

/** What players know a shard by: the id the game joins it with, and the join screen's name for it. */
export interface ShardNames {
  id: string | null
  name: string | null
}

/**
 * A shard as people can tell them apart: its name and the region and number
 * of its id (leveling_galaxy · EUW1B 050 for pub_euw1b_13459838_050), else
 * the last four digits of its zone.
 */
export function shortShard(shard: string, known?: ShardNames): string {
  const id = /^[a-z]+_([a-z0-9]+)_\d+_(\d+)$/i.exec(known?.id ?? '')
  const label = [known?.name, id ? `${id[1].toUpperCase()} ${id[2]}` : known?.id].filter(Boolean).join(' · ')
  if (label) return label
  const digits = /(\d+)$/.exec(shard)?.[1]
  return digits ? `…${digits.slice(-4)}` : shard
}

/**
 * The body a beacon's frame is: the planet or moon name for a planet frame
 * (OOC_Stanton_3_ArcCorp is ArcCorp), null for space (the SolarSystem frame).
 */
export function beaconBody(frame: string): string | null {
  if (frame.startsWith('SolarSystem')) return null
  const parts = frame.replace(/^OOC_/, '').split('_')
  return parts.length >= 3 ? parts.slice(2).join(' ') : parts.join(' ')
}

/** The export file for some beacons, as other players import it. */
export function beaconFile(beacons: Beacon[]) {
  return {
    format: BEACON_FILE_FORMAT,
    version: BEACON_FILE_VERSION,
    beacons: beacons.map(({ name, shard, shard_id, shard_name, frame, pos, system, location, server, set_at }) => ({
      name,
      shard,
      shard_id,
      shard_name,
      frame,
      pos,
      system,
      location,
      server,
      set_at,
    })),
  }
}
