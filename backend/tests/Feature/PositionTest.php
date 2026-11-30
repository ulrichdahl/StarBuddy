<?php

namespace Tests\Feature;

use App\Models\Org;
use App\Models\User;
use Illuminate\Foundation\Testing\RefreshDatabase;
use Illuminate\Support\Carbon;
use Tests\TestCase;

/** Positions for the radar: main-org mates in the same shard and zone only, for a few seconds. */
class PositionTest extends TestCase
{
    use RefreshDatabase;

    public function test_mates_in_the_same_shard_and_zone_see_each_other_for_a_few_seconds(): void
    {
        $me = User::factory()->create(['discord_id' => '1', 'handle' => 'Raven']);
        $mate = User::factory()->create(['discord_id' => '2', 'handle' => 'Simon']);
        $other = User::factory()->create(['discord_id' => '3', 'handle' => 'Zed']);
        $main = Org::create(['name' => 'Syndikatet']);
        $side = Org::create(['name' => 'Nordlys']);
        foreach ([$me, $mate] as $u) {
            $main->memberships()->attach($u->id, ['role' => 'member', 'status' => 'active']);
            $u->forceFill(['main_org_id' => $main->id])->save();
        }
        $side->memberships()->attach($other->id, ['role' => 'member', 'status' => 'active']);

        $here = ['shard' => 'SolarSystem_123', 'zone' => 'OOC_Stanton_3_L2'];
        $this->actingAs($mate)->postJson('/api/positions', $here + ['pos' => [10, 20, 30], 'life' => 'downed'])->assertOk()->assertJson(['mates' => []]);
        $this->actingAs($other)->postJson('/api/positions', $here + ['pos' => [1, 2, 3]])->assertOk();

        $mates = $this->actingAs($me)->postJson('/api/positions', $here + ['pos' => [0, 0, 0]])->assertOk()->json('mates');
        $this->assertCount(1, $mates, 'only main-org mates');
        $this->assertEquals(['Simon', [10, 20, 30], 'downed'], [$mates[0]['handle'], $mates[0]['pos'], $mates[0]['life']]);

        // Another zone sees nobody.
        $this->postJson('/api/positions', ['shard' => 'SolarSystem_123', 'zone' => 'OOC_Stanton_3_ArcCorp', 'pos' => [0, 0, 0]])->assertJson(['mates' => []]);

        // Old positions go.
        Carbon::setTestNow(now()->addSeconds(30));
        $this->postJson('/api/positions', $here + ['pos' => [0, 0, 0]])->assertJson(['mates' => []]);
        Carbon::setTestNow();

        // Stopping removes it at once.
        $this->actingAs($mate)->postJson('/api/positions', $here + ['pos' => [10, 20, 30]]);
        $this->actingAs($mate)->deleteJson('/api/positions')->assertNoContent();
        $this->actingAs($me)->postJson('/api/positions', $here + ['pos' => [0, 0, 0]])->assertJson(['mates' => []]);
        $this->postJson('/api/positions', $here + ['pos' => [0, 0], 'life' => 'asleep'])->assertUnprocessable();
    }
}
