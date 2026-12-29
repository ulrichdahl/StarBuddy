<?php

use Illuminate\Database\Migrations\Migration;
use Illuminate\Database\Schema\Blueprint;
use Illuminate\Support\Facades\Schema;

/**
 * The shard as players know it, next to the SolarSystem_<n> zone that tells
 * shards apart: the id the game joins it with (pub_euw1b_13459838_050) and
 * the name its join screen shows (leveling_galaxy). Either is null when the
 * client did not know it.
 */
return new class extends Migration
{
    public function up(): void
    {
        Schema::table('beacons', function (Blueprint $table) {
            $table->string('shard_id', 128)->nullable();
            $table->string('shard_name', 128)->nullable();
        });
        Schema::table('users', function (Blueprint $table) {
            $table->string('current_shard_id', 128)->nullable();
            $table->string('current_shard_name', 128)->nullable();
        });
    }

    public function down(): void
    {
        Schema::table('beacons', function (Blueprint $table) {
            $table->dropColumn(['shard_id', 'shard_name']);
        });
        Schema::table('users', function (Blueprint $table) {
            $table->dropColumn(['current_shard_id', 'current_shard_name']);
        });
    }
};
