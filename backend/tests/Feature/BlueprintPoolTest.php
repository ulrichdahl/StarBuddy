<?php

namespace Tests\Feature;

use App\Models\Blueprint;
use App\Models\BlueprintOwned;
use App\Models\BlueprintPool;
use App\Models\BlueprintPoolEntry;
use App\Models\User;
use Illuminate\Foundation\Testing\RefreshDatabase;
use Illuminate\Support\Str;
use Tests\TestCase;

/**
 * A blueprint is not bought: finishing a mission draws one recipe from the
 * pool that mission's contract names. The dialog has to answer both halves —
 * which missions feed a pool holding this recipe, and how thin that pool is.
 */
class BlueprintPoolTest extends TestCase
{
    use RefreshDatabase;

    private User $me;

    protected function setUp(): void
    {
        parent::setUp();
        $this->me = User::factory()->create(['discord_id' => '1', 'handle' => 'DK-Raven']);
    }

    private function blueprint(string $key, string $name): Blueprint
    {
        return Blueprint::create(['uuid' => (string) Str::uuid(), 'key' => $key, 'name' => $name]);
    }

    public function test_a_blueprint_lists_the_pools_that_award_it_tightest_first(): void
    {
        $shotgun = $this->blueprint('BP_CRAFT_gmni_shotgun_ballistic_01', 'R97 Shotgun');
        $filler = $this->blueprint('BP_CRAFT_filler', 'Something Else');

        $boss = BlueprintPool::create([
            'key' => 'bp_missionreward_rdc_boss',
            'record' => 'BlueprintPoolRecord.BP_MISSIONREWARD_RDC_Boss',
            'sources' => [[
                'kind' => 'contract', 'contractor' => 'Vaughn', 'chance' => 1.0,
                'missions' => ['End of a Salamander'],
            ]],
        ]);
        // Two blueprints in, so one draw in two.
        foreach ([$shotgun, $filler] as $bp) {
            BlueprintPoolEntry::create([
                'blueprint_pool_id' => $boss->id, 'blueprint_id' => $bp->id,
                'blueprint_key' => strtolower($bp->key), 'weight' => 1,
            ]);
        }

        $solo = BlueprintPool::create([
            'key' => 'bp_reward_shotgun',
            'sources' => [['kind' => 'event', 'event' => 'ORS', 'min_points' => 43200]],
        ]);
        BlueprintPoolEntry::create([
            'blueprint_pool_id' => $solo->id, 'blueprint_id' => $shotgun->id,
            'blueprint_key' => strtolower($shotgun->key), 'weight' => 1,
        ]);

        $response = $this->actingAs($this->me)
            ->getJson("/api/blueprints/{$shotgun->id}")
            ->assertOk();

        // The pool of one is the better chance, so it leads.
        $response->assertJsonPath('missions.0.pool_key', 'bp_reward_shotgun')
            ->assertJsonPath('missions.0.in_pool', 1)
            ->assertJsonPath('missions.0.draw_percent', 100)
            ->assertJsonPath('missions.0.sources.0.event', 'ORS')
            ->assertJsonPath('missions.1.pool_key', 'bp_missionreward_rdc_boss')
            ->assertJsonPath('missions.1.draw_percent', 50)
            ->assertJsonPath('missions.1.sources.0.contractor', 'Vaughn')
            ->assertJsonPath('missions.1.sources.0.missions.0', 'End of a Salamander');

        // The pool's contents, the one being read first and the rest after.
        $response->assertJsonPath('missions.1.contents.0.name', 'R97 Shotgun')
            ->assertJsonPath('missions.1.contents.0.is_this_one', true)
            ->assertJsonPath('missions.1.contents.1.name', 'Something Else')
            ->assertJsonPath('missions.1.contents.1.owned', false);
    }

    public function test_a_pool_says_how_much_of_it_the_player_already_holds(): void
    {
        $mine = $this->blueprint('BP_CRAFT_mine', 'Already Mine');
        $wanted = $this->blueprint('BP_CRAFT_wanted', 'Still Wanted');
        $default = $this->blueprint('BP_CRAFT_default', 'Everyone Has This');
        $default->update(['is_default' => true]);

        BlueprintOwned::create([
            'user_id' => $this->me->id, 'blueprint_id' => $mine->id,
            'blueprint_name' => $mine->name, 'source' => 'manual',
        ]);

        $pool = BlueprintPool::create(['key' => 'bp_missionreward_mixed', 'sources' => []]);
        foreach ([$mine, $wanted, $default] as $bp) {
            BlueprintPoolEntry::create([
                'blueprint_pool_id' => $pool->id, 'blueprint_id' => $bp->id,
                'blueprint_key' => strtolower($bp->key), 'weight' => 1,
            ]);
        }

        // Two of three: the one marked owned, and the one nobody has to earn.
        $this->actingAs($this->me)
            ->getJson("/api/blueprints/{$wanted->id}")
            ->assertOk()
            ->assertJsonPath('missions.0.owned_in_pool', 2)
            ->assertJsonPath('missions.0.owned_percent', 67)
            // The recipe being read leads, then what is still missing, then
            // what the player already holds.
            ->assertJsonPath('missions.0.contents.0.name', 'Still Wanted')
            ->assertJsonPath('missions.0.contents.1.owned', true);
    }

    public function test_the_checklist_carries_each_recipes_pool_progress(): void
    {
        $mine = $this->blueprint('BP_CRAFT_mine', 'Already Mine');
        $wanted = $this->blueprint('BP_CRAFT_wanted', 'Still Wanted');
        BlueprintOwned::create([
            'user_id' => $this->me->id, 'blueprint_id' => $mine->id,
            'blueprint_name' => $mine->name, 'source' => 'manual',
        ]);

        $big = BlueprintPool::create(['key' => 'bp_missionreward_big', 'sources' => [
            ['kind' => 'contract', 'contractor' => 'Vaughn', 'chance' => 1.0, 'missions' => []],
            ['kind' => 'contract', 'contractor' => 'Vaughn', 'chance' => 0.5, 'missions' => []],
            ['kind' => 'contract', 'contractor' => 'Foxwell Enforcement', 'chance' => 1.0, 'missions' => []],
            ['kind' => 'event', 'event' => 'ORS', 'min_points' => 43200],
        ]]);
        foreach ([$mine, $wanted] as $bp) {
            BlueprintPoolEntry::create([
                'blueprint_pool_id' => $big->id, 'blueprint_id' => $bp->id,
                'blueprint_key' => strtolower($bp->key), 'weight' => 1,
            ]);
        }
        // A pool of one holding the same recipe: the smaller pool leads.
        $solo = BlueprintPool::create(['key' => 'bp_reward_wanted', 'sources' => []]);
        BlueprintPoolEntry::create([
            'blueprint_pool_id' => $solo->id, 'blueprint_id' => $wanted->id,
            'blueprint_key' => strtolower($wanted->key), 'weight' => 1,
        ]);

        $rows = collect($this->actingAs($this->me)
            ->getJson('/api/blueprints/catalog?sort=name')
            ->assertOk()
            ->json('data'))
            ->keyBy('name');

        $this->assertSame('bp_reward_wanted', $rows['Still Wanted']['pools'][0]['pool_key']);
        $this->assertSame(0, $rows['Still Wanted']['pools'][0]['owned_in_pool']);
        $this->assertSame('bp_missionreward_big', $rows['Still Wanted']['pools'][1]['pool_key']);
        $this->assertSame(50, $rows['Still Wanted']['pools'][1]['owned_percent']);
        // Who hands each pool out, once each; an event has no contractor.
        $this->assertSame(['Vaughn', 'Foxwell Enforcement'], $rows['Still Wanted']['pools'][1]['factions']);
        $this->assertSame([], $rows['Still Wanted']['pools'][0]['factions']);
        // The one the player holds counts towards the same pool's progress.
        $this->assertSame('bp_missionreward_big', $rows['Already Mine']['pools'][0]['pool_key']);
        $this->assertSame(1, $rows['Already Mine']['pools'][0]['owned_in_pool']);
        $this->assertSame(50, $rows['Already Mine']['pools'][0]['owned_percent']);
    }

    public function test_a_blueprint_no_mission_awards_lists_nothing(): void
    {
        $orphan = $this->blueprint('BP_CRAFT_orphan', 'Nobody Gives This');

        $this->actingAs($this->me)
            ->getJson("/api/blueprints/{$orphan->id}")
            ->assertOk()
            ->assertJsonCount(0, 'missions');
    }

    public function test_a_pool_nothing_awards_is_marked_and_ranked_last(): void
    {
        $armour = $this->blueprint('BP_CRAFT_monde_daimyo', 'Monde Arms Daimyo');

        // The game has both its missions written and neither on the board.
        $shelved = BlueprintPool::create([
            'key' => 'bp_missionreward_rdc_boss',
            'awardable' => false,
            'sources' => [[
                'kind' => 'contract', 'contractor' => 'Bounty Hunters Guild', 'chance' => 0.75,
                'missions' => [['title' => 'High-Risk Bounty: … at QV Breaker Station', 'unreleased' => true]],
            ]],
        ]);
        $live = BlueprintPool::create([
            'key' => 'bp_missionreward_rdc_generic',
            'awardable' => true,
            'sources' => [[
                'kind' => 'contract', 'contractor' => 'Vaughn', 'chance' => 1.0,
                'missions' => [['title' => 'A Well Deserved Break', 'unreleased' => false]],
            ]],
        ]);
        foreach ([$shelved, $live] as $pool) {
            BlueprintPoolEntry::create([
                'blueprint_pool_id' => $pool->id, 'blueprint_id' => $armour->id,
                'blueprint_key' => strtolower($armour->key), 'weight' => 1,
            ]);
        }

        // Both pools hold only this recipe, so the draw is equal and what
        // separates them is whether a player can go and earn it.
        $this->actingAs($this->me)
            ->getJson("/api/blueprints/{$armour->id}")
            ->assertOk()
            ->assertJsonPath('missions.0.pool_key', 'bp_missionreward_rdc_generic')
            ->assertJsonPath('missions.0.awardable', true)
            ->assertJsonPath('missions.1.pool_key', 'bp_missionreward_rdc_boss')
            ->assertJsonPath('missions.1.awardable', false)
            ->assertJsonPath('missions.1.sources.0.missions.0.unreleased', true);

        // And the checklist ranks it the same way, so the column shows the
        // pool worth flying for.
        $this->actingAs($this->me)
            ->getJson('/api/blueprints/catalog')
            ->assertOk()
            ->assertJsonPath('data.0.pools.0.pool_key', 'bp_missionreward_rdc_generic')
            ->assertJsonPath('data.0.pools.1.awardable', false);
    }

    public function test_the_reference_file_flags_the_missions_the_game_has_not_released(): void
    {
        $data = json_decode((string) file_get_contents(database_path('data/blueprint-pools.json')), true);
        $pools = collect($data['pools']);

        // Every mission carries the flag, so nothing reads as live by default.
        $missions = $pools->flatMap(fn ($p) => collect($p['sources'])->where('kind', 'contract')->flatMap->missions);
        $this->assertNotEmpty($missions);
        $missions->each(fn ($m) => $this->assertArrayHasKey('unreleased', $m));

        // The Monde Daimyo armour's pool is the one that prompted this: both
        // of its missions are written and neither is on the board.
        $boss = $pools->firstWhere('key', 'bp_missionreward_rdc_boss');
        $this->assertNotNull($boss);
        $this->assertFalse($boss['awardable']);
    }

    public function test_the_pool_label_keeps_the_casing_the_record_has(): void
    {
        $pool = BlueprintPool::make([
            'key' => 'bp_missionreward_headhunters_mercenaryfps_eliminateall_regionab',
            'record' => 'BlueprintPoolRecord.BP_MISSIONREWARD_HeadHunters_MercenaryFPS_EliminateALL_RegionAB',
        ]);

        // The key is lowercased in the game files; the record is not, and that
        // is the only thing standing between a label and one long word.
        $this->assertSame('Head Hunters Mercenary FPS Eliminate ALL Region AB', $pool->label());
    }

    public function test_the_reference_file_matches_the_recipe_catalogue(): void
    {
        $data = json_decode((string) file_get_contents(database_path('data/blueprint-pools.json')), true);
        $this->assertNotEmpty($data['pools'] ?? [], 'the shipped pool reference is readable');

        // Every pool entry names a blueprint by key, and the sync matches on
        // it case-insensitively — so a key that stops looking like one (a
        // path, a file name) is the bug this catches. Nearly all start bp_;
        // 5.0 has a blueprint record named bare (kap_combat_heavy_helmet_01_04_01).
        foreach ($data['pools'] as $pool) {
            $this->assertNotSame('', $pool['key']);
            foreach ($pool['blueprints'] as $entry) {
                $this->assertMatchesRegularExpression('/^[a-z0-9_]+$/i', $entry['key'], "{$pool['key']} names a blueprint oddly");
            }
        }
    }
}
