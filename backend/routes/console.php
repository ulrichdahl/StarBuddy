<?php

use Illuminate\Foundation\Inspiring;
use Illuminate\Support\Facades\Artisan;

Artisan::command('inspire', function () {
    $this->comment(Inspiring::quote());
})->purpose('Display an inspiring quote');

use Illuminate\Support\Facades\Schedule;

// Keep the game data current; patches change items and blueprints.
Schedule::command('starbuddy:sync-item-catalog')->dailyAt('04:40'); // ~125 wiki pages, done well before 05:00
Schedule::command('starbuddy:sync-blueprints')->dailyAt('05:00');
Schedule::command('starbuddy:sync-items')->dailyAt('05:10');
// Recipes the wiki has not published yet, from the game files; before
// resource types, which learn new materials from recipe ingredients.
Schedule::command('starbuddy:sync-game-blueprints')->dailyAt('05:12');
Schedule::command('starbuddy:sync-resource-types')->dailyAt('05:15');
Schedule::command('starbuddy:sync-scan-signatures')->dailyAt('05:20');
// Both signature and band references live in the repo, so a nightly run only
// re-applies a file that changes when someone edits it for a patch.
Schedule::command('starbuddy:sync-quality-bands')->dailyAt('05:25');
// After the blueprints, whose keys the pools are matched on.
Schedule::command('starbuddy:sync-blueprint-pools')->dailyAt('05:27');
Schedule::command('starbuddy:sync-locations')->dailyAt('05:30');
Schedule::command('starbuddy:sync-rarity')->weeklyOn(1, '05:50');

// RSI service status: the maintenance notice lands ~30 min before servers
// drop, so this runs every minute and alerts on the first sight of it.
Schedule::command('starbuddy:poll-rsi-status')->everyMinute()->withoutOverlapping()->runInBackground();
