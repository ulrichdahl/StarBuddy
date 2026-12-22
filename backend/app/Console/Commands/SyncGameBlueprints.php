<?php

namespace App\Console\Commands;

use App\Models\Blueprint;
use App\Support\CraftModifiers;
use Illuminate\Console\Command;

/**
 * Add the recipes the wiki has not published yet, from the game's own files
 * (database/data/blueprints.json, written by scripts/extract-blueprints.py).
 *
 * The wiki API follows a patch by days or weeks, and until it does a new
 * patch's blueprint rewards name recipes the catalogue lacks. The file holds
 * every recipe in the patch, keyed by the same uuid the wiki uses, but only
 * the missing ones are added: a recipe the wiki has stays the wiki's, and
 * once the wiki publishes one added here, starbuddy:sync-blueprints updates
 * that same row.
 */
class SyncGameBlueprints extends Command
{
    protected $signature = 'starbuddy:sync-game-blueprints {--file= : Another blueprints.json}';

    protected $description = 'Add recipes the wiki lacks from database/data/blueprints.json (the game files)';

    private const FILE = 'data/blueprints.json';

    public function handle(): int
    {
        $path = $this->option('file') ?: database_path(self::FILE);
        $data = json_decode((string) @file_get_contents($path), true);
        if (! is_array($data) || ! isset($data['blueprints'])) {
            $this->error("Could not read {$path}.");

            return self::FAILURE;
        }

        $known = Blueprint::pluck('uuid')->filter()->flip();
        $version = "{$data['patch']} (game files)";
        $added = 0;

        foreach ($data['blueprints'] as $bp) {
            if (isset($known[$bp['uuid']])) {
                continue;
            }
            Blueprint::create([
                'uuid' => $bp['uuid'],
                'key' => $bp['key'],
                'name' => $bp['name'],
                'item_class' => $bp['item_class'],
                'item_uuid' => $bp['item_uuid'],
                'type' => $bp['type'],
                'type_label' => $bp['type_label'],
                'sub_type' => $bp['sub_type'],
                'grade' => $bp['grade'],
                'is_default' => (bool) $bp['is_default'],
                'craft_time_seconds' => $bp['craft_time_seconds'],
                'game_version' => $version,
                'tags' => $bp['tags'],
                'ingredients' => $bp['ingredients'],
                // Marked current, so CraftModifiers::enrich does not ask the
                // wiki for a recipe it does not have.
                'requirement_groups' => ['v' => CraftModifiers::VERSION, 'groups' => $bp['requirement_groups']],
            ]);
            $added++;
        }

        $this->info("Added {$added} recipes from the game files (patch {$data['patch']}); ".count($data['blueprints']).' in the file.');

        $linked = \App\Support\BlueprintLinker::linkUnlinked();
        $this->info("Linked {$linked} owned blueprints to recipes.");

        return self::SUCCESS;
    }
}
