<?php

namespace Tests\Feature;

use App\Models\Blueprint;
use App\Support\CraftModifiers;
use Illuminate\Foundation\Testing\RefreshDatabase;
use Tests\TestCase;

/**
 * A new patch's recipes come from the game files until the wiki has them;
 * a recipe the wiki already has stays the wiki's.
 */
class SyncGameBlueprintsTest extends TestCase
{
    use RefreshDatabase;

    private function file(array $blueprints): string
    {
        $path = tempnam(sys_get_temp_dir(), 'bp');
        file_put_contents($path, json_encode(['patch' => '5.0', 'blueprints' => $blueprints]));

        return $path;
    }

    private function recipe(string $uuid, string $key, string $name): array
    {
        return [
            'uuid' => $uuid, 'key' => $key, 'name' => $name,
            'item_class' => 'crlf_medgun_vial_01', 'item_uuid' => 'f10cba0e-bb94-4438-a628-5128913bb995',
            'type' => 'WeaponAttachment', 'type_label' => 'Weapon Attachment', 'sub_type' => 'Magazine', 'grade' => '1',
            'is_default' => false, 'craft_time_seconds' => 10,
            'tags' => ['Weapon Attachment', 'Magazine', 'Grade 1'],
            'ingredients' => [
                ['name' => 'RMC', 'kind' => 'resource', 'quantity_mscu' => 10, 'quantity_pieces' => null],
                ['name' => 'Degnous Root', 'kind' => 'item', 'quantity_mscu' => null, 'quantity_pieces' => 1],
            ],
            'requirement_groups' => [
                ['key' => 'CANISTER', 'name' => 'Case', 'material' => 'RMC', 'kind' => 'resource', 'min_quality' => 0, 'modifiers' => []],
            ],
        ];
    }

    public function test_only_recipes_the_wiki_lacks_are_added(): void
    {
        Blueprint::create(['uuid' => '180baf29-ed81-42e2-a5a7-82b1f3dbc07f', 'key' => 'BP_CRAFT_ksar_sniper_ballistic_01', 'name' => 'Scalpel Sniper Rifle', 'game_version' => '4.10.3-LIVE']);

        $file = $this->file([
            $this->recipe('180baf29-ed81-42e2-a5a7-82b1f3dbc07f', 'BP_CRAFT_ksar_sniper_ballistic_01', 'Scalpel (game files)'),
            $this->recipe('9273312a-6572-4b09-97b7-8d885078bb4d', 'BP_CRAFT_crlf_medgun_vial_01', 'ParaMed Refill'),
        ]);
        $this->artisan('starbuddy:sync-game-blueprints', ['--file' => $file])->assertSuccessful();
        // Twice is the same as once.
        $this->artisan('starbuddy:sync-game-blueprints', ['--file' => $file])->assertSuccessful();
        unlink($file);

        $this->assertSame(2, Blueprint::count());
        $this->assertSame('Scalpel Sniper Rifle', Blueprint::where('key', 'BP_CRAFT_ksar_sniper_ballistic_01')->value('name'));

        $new = Blueprint::where('uuid', '9273312a-6572-4b09-97b7-8d885078bb4d')->first();
        $this->assertSame('ParaMed Refill', $new->name);
        $this->assertSame('5.0 (game files)', $new->game_version);
        $this->assertSame('Degnous Root', $new->ingredients[1]['name']);
        $this->assertSame(CraftModifiers::VERSION, $new->requirement_groups['v']);
        $this->assertSame('Case', $new->requirement_groups['groups'][0]['name']);
    }

    public function test_the_shipped_file_reads(): void
    {
        $this->artisan('starbuddy:sync-game-blueprints')->assertSuccessful();
        $this->assertGreaterThan(1000, Blueprint::count());
        $this->assertSame(8, Blueprint::where('is_default', true)->count());
    }
}
