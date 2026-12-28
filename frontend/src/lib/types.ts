/** Entities exposed by the StarBuddy Laravel API. */
import type { RequirementGroup } from './craftModifiers'

export interface Org {
  id: number
  name: string
  tag?: string
  /** RSI Spectrum id, when the org registered one. */
  sid?: string | null
  /** The caller's membership, on orgs listed under GET /api/me. */
  pivot?: { role: OrgRole; status: OrgMembershipStatus }
}

/** Authenticated member, from GET /api/me. */
export interface Me {
  id: number
  // Star Citizen handle — null until the member sets it.
  handle: string | null
  discord_username: string
  avatar_url: string | null
  // UI language ('en' | 'da'); null until first login stores the browser's.
  locale: string | null
  /** Where the player's points go; always set while they are in an org. */
  main_org_id: number | null
  /** Active orgs, the main org first. */
  orgs: Org[]
  /** Holds the tester role in the home Discord guild: scan training is shown. */
  is_tester: boolean
}

export type OrgRole = 'member' | 'manager' | 'officer' | 'admin'

export type OrgMembershipStatus = 'pending' | 'active'

/** The caller's own membership in an org; null when not a member. */
export interface OrgMembership {
  role: OrgRole
  status: OrgMembershipStatus
}

/** One org with pooled stats, from GET /api/orgs. */
export interface OrgSummary {
  id: number
  name: string
  member_count: number
  total_scu: number
  total_pieces: number
  blueprint_count: number
  membership: OrgMembership | null
  /** Join requests waiting for a manager; null unless the caller manages the org. */
  pending_count?: number | null
}

/** One member row, from GET /api/orgs/{id}/members (managers only). */
export interface OrgMember {
  id: number
  name: string
  handle: string | null
  avatar_url: string | null
  role: OrgRole
  status: OrgMembershipStatus
}

export interface DashboardStats {
  total_resources_scu: number
  blueprint_count: number
  open_refinery_orders: number
}

export type ResourceUnit = 'scu' | 'pieces'

export interface ResourceType {
  id: number
  name: string
  category: string
  unit: ResourceUnit
  /** Qualities commonly seen for this resource, used for quick-pick chips. */
  known_qualities?: number[]
  /** Derived from spawn probabilities: common … legendary. */
  rarity?: string | null
}

export interface Location {
  id: number
  name: string
  // Star system for grouping; null on personal locations (ships, bases).
  system?: string | null
  kind?: string
}

export type Visibility = 'private' | 'org'

export interface ResourceStack {
  id: number
  user_id: number
  /** Owner (id, name, handle) — org-visible stacks of org mates are listed too. */
  user: { id: number; name: string | null; handle: string | null } | null
  resource_type: Pick<ResourceType, 'name' | 'category' | 'unit' | 'rarity'>
  /** The refinery is still working on this stack; it is owned but not in hand. */
  refining?: boolean
  /** Which refinery is holding it. */
  refining_at?: string | null
  quality: number | null
  /** Quantity in milli-SCU (1 crate = 1 mSCU = 0.001 SCU). */
  quantity_mscu: number | null
  quantity_pieces: number | null
  location: Location
  visibility: Visibility
  updated_at: string
}

export interface CreateResourceStack {
  resource_type_id: number
  quality: number | null
  quantity_mscu?: number
  quantity_pieces?: number
  location_id: number
  visibility: Visibility
}

export interface ItemStack {
  id: number
  user_id: number
  item_class: string
  item_name: string | null
  quality: number | null
  quantity: number
  location: Location
  visibility: Visibility
  source: string
  // Links a crafted stack to its craft.completed audit row — undoable.
  craft_id: number | null
  updated_at: string
}

export interface CreateItemStack {
  item_class: string
  /** Display name from the catalog; null for a free-typed class. */
  item_name?: string | null
  /** Crafted and bought gear carries a grade; null for plain items. */
  quality?: number | null
  quantity: number
  location_id: number
  visibility: Visibility
}

/** Game item from the synced wiki catalog (`/api/items`). All fields are game data, shown verbatim. */
export interface Item {
  id: number
  uuid: string
  name: string
  class_name: string | null
  type: string | null
  type_label: string | null
  sub_type_label: string | null
  manufacturer: string | null
  size: number | null
  grade: string | null
}

export interface Blueprint {
  id: number
  name: string
  category?: string
}

export interface OwnedBlueprint {
  id: number
  // Raw (possibly pack-localized) name from the log or manual entry.
  blueprint_name: string
  // Canonical item class resolved by the desktop client; null if unresolved.
  item_class: string | null
  // Linked recipe-DB entry once resolved server-side; null until then.
  blueprint: Blueprint | null
  user?: { id: number; name: string; handle: string | null }
  acquired_at?: string | null
  source: string
}

/** One row of a work order's material table, as the terminal printed it. */
export interface RefineryMaterial {
  resource: string
  quality: number | null
  qty: number | null
  yield_amount: number | null
  to_do: number | null
  done: number | null
  refine: boolean
  /** The unit the amounts are counted in; the terminal works in cSCU. */
  unit?: string
}

export interface RefineryOrder {
  id: number
  station: string
  /** The refinery as a place, so its yields have somewhere to sit. */
  location: Location | null
  method: string | null
  work_order_number: number | null
  state: 'setup' | 'processing' | 'completed' | null
  materials: RefineryMaterial[]
  unit: string
  duration_seconds: number | null
  cost: number | null
  yield_total: number | null
  placed_at: string | null
  eta: string | null
  completed_at: string | null
  collected_at: string | null
  collected_location: Location | null
  source: string
  /** The refinery is still holding it. */
  open: boolean
  /** Whether the org can see the haul. Private unless it was shared. */
  visibility: Visibility
}

/** GET /api/refinery-orders/{id} — the order with everything the capture saw. */
export interface RefineryOrderDetail extends RefineryOrder {
  capture: {
    captures?: number
    ship?: string | null
    capacity_percent?: number | null
    method_traits?: string | null
    in_manifest?: number | null
    to_refine?: number | null
    elapsed_ms?: number
    lines?: string[]
  } | null
  stacks: { id: number; resource: string | null; quality: number; quantity: number; unit: string | null }[]
  /** Materials with no catalogue entry, so no stack could be made for them. */
  unmatched: string[]
}

/** One parsed CSV line from POST /api/import/resources/preview. */
export interface ImportPreviewRow {
  line: number
  data: Record<string, string>
  errors: string[]
}

export interface ImportPreview {
  rows: ImportPreviewRow[]
  valid_count: number
  error_count: number
  token: string
}

/** Body for DELETE /api/admin/inventory. */
export interface BulkClearRequest {
  org_id?: number
  // Patch reset: every material stack of every org member (private included).
  everything?: boolean
  // With `everything`: only these resource categories (omit = all).
  resource_categories?: string[]
  // With `everything`: also remove item stacks (crafted items etc.).
  items?: boolean
  resource_type_id?: number
  category?: string
  member_id?: number
  location_id?: number
  // Also clear members' private stashes (implied by `everything`).
  include_private?: boolean
}

/** DELETE /api/me/inventory: the player's own stock, private and org-visible alike. */
export interface OwnClearRequest {
  everything?: boolean
  resource_categories?: string[]
  items?: boolean
  resource_type_id?: number
  category?: string
  item_class?: string
  location_id?: number
}

export interface BulkClearResult {
  cleared: { resource_stacks: number; item_stacks: number }
}

/** One row of GET /api/blueprints/catalog: a blueprint in kiosk order and who owns it. */
export interface CatalogRow {
  id: number
  name: string
  /** Fabrication-kiosk category / subcategory keys ("armor", "helmets"). */
  category: string
  subcategory: string
  category_label: string
  type_display: string | null
  grade: string | null
  /** Ship components and vehicle weapons only. */
  size: number | null
  is_default: boolean
  owned_by_me: boolean
  my_owned_id: number | null
  owner_ids: number[]
  /** Org members besides the viewer who own it. */
  owner_count: number
  owners: string[]
  /** The reward pools awarding it, smallest first. */
  pools: PoolProgress[]
}

/** One pool a recipe is in, and how far through it the viewer is. */
export interface PoolProgress {
  pool_key: string
  pool_label: string
  /** Who hands the pool out (contractors), unique; empty for an event pool. Optional: older servers omit it. */
  factions?: string[]
  awardable: boolean
  in_pool: number
  owned_in_pool: number
  owned_percent: number | null
}

/** Which ledger a handover came out of. */
export type StockKind = 'material' | 'item'

/** One line as it read when a hold changed hands. */
export interface TransferLine {
  name: string | null
  quality: number | null
  quantity: number
  unit: string | null
  location: string | null
  /** Materials only. */
  resource_type_id?: number | null
  category?: string | null
  /** Items only. */
  item_class?: string | null
}

/** GET /api/stock-transfers: a hold handed over, either direction. */
export interface StockTransfer {
  id: number
  stock: StockKind
  /** 'out' when the viewer handed it over, 'in' when they received it. */
  direction: 'out' | 'in'
  counterparty: string | null
  known_player: boolean
  /** aUEC. Zero is a real price, and how a gift is recorded. */
  price: number
  location: Location | null
  lines: TransferLine[]
  note: string | null
  created_at: string | null
}

/** GET /api/blueprints/{id}: what a blueprint is, for the info dialog. */
export interface BlueprintInfo {
  blueprint: {
    id: number
    name: string
    item_class: string | null
    type: string | null
    sub_type: string | null
    grade: string | null
    craft_time_seconds: number | null
    is_default: boolean
    description: string | null
    image_url: string | null
    manufacturer: string | null
    type_display: string | null
    game_version: string | null
    // eslint-disable-next-line @typescript-eslint/no-explicit-any
    item_meta: { mass?: number; size?: number; stats?: Record<string, any> } | null
  }
  category_label: string
  owned_by_me: boolean
  owners: { id: number; handle: string; mine: boolean }[]
  /** The recipe's slots and the stats their materials modify. */
  requirement_groups: RequirementGroup[]
  /** How far crafting can move each modified game property: property_key → span. */
  stat_ranges: Record<string, { min_percent: number; max_percent: number }>
  /** The reward pools holding this blueprint, tightest draw first. */
  missions: BlueprintPool[]
  /** Pinned as a craft target, and how many; null when not pinned. */
  craft_target: { quantity: number } | null
}

/** One mission, and whether the game has it on the board yet. */
export interface PoolMission {
  title: string | null
  /** Marked notForRelease in the game data: written, but not live. */
  unreleased: boolean
}

/** Who hands a pool out: a contractor's missions, or an event's reward tier. */
export type PoolSource =
  | { kind: 'contract'; contractor: string | null; chance: number; missions: PoolMission[] }
  | { kind: 'event'; event: string; min_points: number }

/** One recipe in a pool, and whether the player already holds it. */
export interface PoolMember {
  blueprint_id: number | null
  key: string
  name: string | null
  draw_percent: number | null
  owned: boolean
  is_this_one: boolean
  /** Org members holding it, the viewer included. */
  holders: { id: number; handle: string | null }[]
}

/**
 * One reward pool a blueprint sits in. Completing a mission that names the
 * pool draws one blueprint from it, so `draw_percent` is this recipe's share
 * and `owned_percent` is how far through the pool the player already is.
 */
export interface BlueprintPool {
  pool_key: string
  pool_label: string
  /** False when nothing on the board can hand this pool out today. */
  awardable: boolean
  in_pool: number
  owned_in_pool: number
  owned_percent: number | null
  contents: PoolMember[]
  draw_percent: number | null
  sources: PoolSource[]
  /** Held by anyone in the org, or free to everyone. */
  owned_in_pool_org: number
  /** The viewer is farming this pool. */
  tracked: boolean
  /** Contractors handing the pool out. */
  factions: string[]
}

export interface CatalogCategory {
  key: string
  label: string
  subs: { key: string; label: string }[]
}

/** Laravel paginator envelope plus the org members (matrix columns) and the kiosk categories. */
export interface CatalogResponse {
  data: CatalogRow[]
  total: number
  per_page: number
  current_page: number
  last_page: number
  members: { id: number; handle: string }[]
  categories: CatalogCategory[]
}

// ── RSI service status (mirrored from status.robertsspaceindustries.com) ──

export type StatusSeverity = 'maintenance' | 'disrupted' | 'down' | 'notice' | string

export interface StatusIncident {
  id: number
  slug: string
  title: string
  severity: StatusSeverity
  resolved: boolean
  informational: boolean
  affected: string[]
  body_html: string | null
  // Plain text with **bold** markers, paragraphs separated by blank lines.
  body_text: string
  // Announced server shutdown, when the notice states one.
  shutdown_at: string | null
  permalink: string | null
  started_at: string | null
  updated_at: string | null
  resolved_at: string | null
  // Changes whenever RSI edits the notice — drives "new alert" detection.
  version: string | null
}

export interface RsiStatus {
  summary: string
  systems: { name: string; status: string }[]
  fetched_at: string | null
  status_url: string
  active: StatusIncident[]
  recent: StatusIncident[]
}

/** One org member as a column in the Org matrix views. */
export interface MatrixMember {
  id: number
  handle: string
}

/** What one member holds of a grouped row. */
export interface OrgHolding {
  quantity: number
  stacks: number
}

interface OrgRowBase {
  key: string
  total: number
  stacks: number
  holder_count: number
  /** Keyed by user id (JSON object keys are strings). */
  holders: Record<string, OrgHolding>
}

/** `/api/org/items`: org-visible item stacks grouped per item class. */
export interface OrgItemRow extends OrgRowBase {
  name: string
  item_class: string
}

/** `/api/org/materials`: org-visible resource stacks grouped per material + quality. */
export interface OrgMaterialRow extends OrgRowBase {
  resource_type: Pick<ResourceType, 'id' | 'name' | 'category' | 'unit' | 'rarity'> | null
  quality: number
}

export interface OrgInventoryExtra {
  members: MatrixMember[]
}

export type CompetitionPeriod = 'month' | 'all'
/** The scored categories: all from Game.log activity. */
export type CompetitionMetric = 'mission' | 'refinery' | 'travel'

export interface CompetitionKind {
  points: number
  /** Points per contributing pilot: what the category ranks by. */
  per_pilot: number
  events: number
}

/** One org's line on the leaderboard, from GET /api/dashboard/competition. */
export interface CompetitionOrg {
  id: number
  name: string
  sid: string | null
  member_count: number
  /** Pilots who scored for the org in the period. */
  contributors: number
  points: number
  /** Points per contributing pilot. */
  score: number
  kinds: Record<CompetitionMetric, CompetitionKind>
  /** Side information typed in the app, never ranked. */
  refinery_orders: number
  resources_scu: number
  rank: Record<CompetitionMetric | 'overall', number>
  /** Places climbed since the comparison window; null when unknown. */
  trend: number | null
  mine: boolean
}

/** One member of the caller's own org, from GET /api/dashboard/members. */
export interface OrgMemberScore {
  id: number
  handle: string
  avatar_url: string | null
  points: number
  rank: number
  kinds: Record<CompetitionMetric, { points: number; events: number }>
}

export interface Competition {
  period: CompetitionPeriod
  from: string | null
  to: string
  my_org_id: number | null
  orgs: CompetitionOrg[]
  contribution: Record<CompetitionMetric, { mine: number; org: number }> | null
}

/**
 * A location beacon set in the desktop client, from GET /api/beacons: a
 * point in one coordinate frame on one game shard.
 */
export interface Beacon {
  id: number
  name: string
  /** The exact SolarSystem_<n> zone: one star system on one game shard. */
  shard: string
  /** The id the game joins the shard with (pub_euw1b_13459838_050); null when the client did not know it. */
  shard_id: string | null
  /** The name the game's join screen shows (leveling_galaxy), when the client knew it. */
  shard_name: string | null
  /** OOC_<system>_<n>_<planet> for a planet (turns with it), or the shard name for space. */
  frame: string
  /** Metres in the frame. */
  pos: [number, number, number]
  system: string | null
  location: string | null
  server: string | null
  set_at: string
  /** Shared with the owner's org mates. */
  shared: boolean
  mine: boolean
  owner: { id: number; name: string }
}

/** The shard the player's client last reported, from GET /api/me/shard. */
export interface CurrentShard {
  shard: string | null
  id: string | null
  name: string | null
  at: string | null
}
