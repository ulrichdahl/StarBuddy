<?php

use Illuminate\Database\Migrations\Migration;
use Illuminate\Database\Schema\Blueprint;
use Illuminate\Support\Facades\Schema;

/**
 * From the desktop client's screen reader and the game's telemetry: the
 * star map's name for where the player is (`ARC L2`, `Area18`), the zone it
 * is in (to tell who is near), and whether the player is down or dead.
 */
return new class extends Migration
{
    public function up(): void
    {
        Schema::table('user_presence', function (Blueprint $table) {
            $table->string('place', 128)->nullable()->after('location');
            $table->string('zone', 128)->nullable()->after('place');
            $table->string('life', 16)->nullable()->after('zone');
        });
    }

    public function down(): void
    {
        Schema::table('user_presence', function (Blueprint $table) {
            $table->dropColumn(['place', 'zone', 'life']);
        });
    }
};
